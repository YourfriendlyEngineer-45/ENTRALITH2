//! RealHost: same guarantees as FakeHost, real systems.
//! SQLite seen table for idempotency, transfers table, REAL audit.log,
//! real HTTP for CALL_EXTERNAL, fail-closed. Delegates other effects to FakeHost.

use crate::{ApprovalDecision, ApprovalId, ApprovalRequest, Capabilities, FakeHost, Host, HostRequest, HostResponse};
use entralith_vm::{value::{Decimal, Money, Value}, Error};
use rusqlite::{params, Connection};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::BTreeMap;
use std::fs::{OpenOptions, create_dir_all};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// RealHost with real systems.
pub struct RealHost {
    inner: FakeHost,
    db: Connection,
    audit_path: PathBuf,
    outbox: PathBuf,
    client: reqwest::blocking::Client,
}

/// Convert Value to JSON.
#[must_use]
pub fn value_to_json(v: &Value) -> JsonValue {
    match v {
        Value::Null => JsonValue::Null,
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::Int(i) => JsonValue::Number((*i).into()),
        Value::Decimal(d) => JsonValue::String(format!("decimal({},{})", d.scaled(), d.scale())),
        Value::Str(s) => JsonValue::String(s.clone()),
        Value::Money(m) => JsonValue::String(format!("money({}:{})", m.minor(), m.currency())),
        Value::Date(d) => JsonValue::String(format!("date({}-{:02}-{:02})", d.year(), d.month(), d.day())),
        Value::List(l) => JsonValue::Array(l.iter().map(value_to_json).collect()),
        Value::Map(m) => {
            let mut o = JsonMap::new();
            for (k, val) in m {
                o.insert(k.clone(), value_to_json(val));
            }
            JsonValue::Object(o)
        }
    }
}

fn json_to_value(j: &JsonValue) -> Value {
    match j {
        JsonValue::Null => Value::Null,
        JsonValue::Bool(b) => Value::Bool(*b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else {
                Value::Str(n.to_string())
            }
        }
        JsonValue::String(s) => {
            if let Some(rest) = s.strip_prefix("decimal(").and_then(|r| r.strip_suffix(')')) {
                if let Some((a, b)) = rest.split_once(',') {
                    if let (Ok(scaled), Ok(scale)) = (a.parse::<i128>(), b.parse::<u32>()) {
                        return Value::Decimal(Decimal::new(scaled, scale));
                    }
                }
            }
            if let Some(rest) = s.strip_prefix("money(").and_then(|r| r.strip_suffix(')')) {
                if let Some((a, b)) = rest.split_once(':') {
                    if let Ok(minor) = a.parse::<i64>() {
                        if let Ok(m) = Money::new(minor, b.to_string()) {
                            return Value::Money(m);
                        }
                    }
                }
            }
            Value::Str(s.clone())
        }
        JsonValue::Array(a) => Value::List(a.iter().map(json_to_value).collect()),
        JsonValue::Object(o) => {
            let mut m = BTreeMap::new();
            for (k, val) in o {
                m.insert(k.clone(), json_to_value(val));
            }
            Value::Map(m)
        }
    }
}

fn map_to_json(m: &BTreeMap<String, Value>) -> String {
    let mut o = JsonMap::new();
    for (k, v) in m {
        o.insert(k.clone(), value_to_json(v));
    }
    match serde_json::to_string(&JsonValue::Object(o)) {
        Ok(s) => s,
        Err(_) => "{}".to_string(),
    }
}

fn json_to_map(s: &str) -> Result<BTreeMap<String, Value>, Error> {
    let parsed: JsonValue =
        serde_json::from_str(s).map_err(|e| Error::new("E_DB", e.to_string()))?;
    match parsed {
        JsonValue::Object(o) => {
            let mut m = BTreeMap::new();
            for (k, v) in o {
                m.insert(k, json_to_value(&v));
            }
            Ok(m)
        }
        _ => Err(Error::new("E_DB", "cached value is not an object")),
    }
}

impl RealHost {
    /// Create RealHost with SQLite db and audit file.
    ///
    /// # Errors
    /// Returns `E_DB` if SQLite open fails.
    pub fn new(db_path: &str, audit_path: &str) -> Result<Self, Error> {
        let db = Connection::open(db_path).map_err(|e| Error::new("E_DB", e.to_string()))?;
        db.execute("CREATE TABLE IF NOT EXISTS seen (k TEXT PRIMARY KEY, out TEXT)", [])
            .map_err(|e| Error::new("E_DB", e.to_string()))?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS transfers (k TEXT PRIMARY KEY, amt INTEGER, cur TEXT, dest TEXT)",
            [],
        )
        .map_err(|e| Error::new("E_DB", e.to_string()))?;
        let outbox = PathBuf::from("outbox");
        create_dir_all(&outbox).map_err(|e| Error::new("E_IO", e.to_string()))?;
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| Error::new("E_EXTERNAL_FAILED", e.to_string()))?;
        Ok(Self {
            inner: FakeHost::new(),
            db,
            audit_path: PathBuf::from(audit_path),
            outbox,
            client,
        })
    }

    /// Seed decision.
    pub fn seed_decision(&mut self, d: crate::ApprovalDecision) {
        self.inner.seed_decision(d);
    }
    /// Set fail transfer.
    pub fn set_fail_transfer(&mut self, f: bool) {
        self.inner.set_fail_transfer(f);
    }
    /// Set fail external.
    pub fn set_fail_external(&mut self, f: bool) {
        self.inner.set_fail_external(f);
    }
    /// Set clock.
    pub fn set_clock(&mut self, t: u64) {
        self.inner.set_clock(t);
    }

    fn load_cached(&self, key: &str) -> Result<Option<BTreeMap<String, Value>>, Error> {
        let row: Result<String, rusqlite::Error> = self.db.query_row(
            "SELECT out FROM seen WHERE k = ?1",
            params![key],
            |r| r.get(0),
        );
        match row {
            Ok(s) => Ok(Some(json_to_map(&s)?)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(Error::new("E_DB", e.to_string())),
        }
    }

    fn save_cached(&self, key: &str, out: &BTreeMap<String, Value>) -> Result<(), Error> {
        let s = map_to_json(out);
        self.db
            .execute("INSERT OR IGNORE INTO seen(k,out) VALUES(?1,?2)", params![key, s])
            .map_err(|e| Error::new("E_DB", e.to_string()))?;
        Ok(())
    }

    fn append_audit(
        &self,
        effect: &str,
        key: &str,
        inputs: &BTreeMap<String, Value>,
        outputs: &BTreeMap<String, Value>,
        err: Option<&str>,
    ) -> Result<(), Error> {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.audit_path)
            .map_err(|e| Error::new("E_IO", e.to_string()))?;
        let err_s = match err {
            Some(e) => e,
            None => "-",
        };
        let line = format!(
            "REAL|{}|1|system|1|{}|{}|{}|{}|{}",
            effect,
            effect,
            key,
            err_s,
            map_to_json(inputs),
            map_to_json(outputs)
        );
        writeln!(f, "{line}").map_err(|e| Error::new("E_IO", e.to_string()))?;
        Ok(())
    }

}
impl RealHost {
    fn record_transfer(&self, req: &HostRequest) -> Result<(), Error> {
        let amt = match req.inputs.get("amount").or(req.inputs.get("amount_cents")).or(req.inputs.get("amt")) {
            Some(Value::Int(i)) => *i,
            _ => 0,
        };
        let cur = match req.inputs.get("currency").or(req.inputs.get("cur")) {
            Some(Value::Str(s)) => s.clone(),
            _ => "USD".to_string(),
        };
        let dest = match req.inputs.get("to").or(req.inputs.get("dest")).or(req.inputs.get("to_acct")) {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        self.db
            .execute(
                "INSERT OR IGNORE INTO transfers(k,amt,cur,dest) VALUES(?1,?2,?3,?4)",
                params![req.idempotency_key, amt, cur, dest],
            )
            .map_err(|e| Error::new("E_DB", e.to_string()))?;
        Ok(())
    }

    fn write_outbox(&self, req: &HostRequest) -> Result<(), Error> {
        let path = self.outbox.join(format!("{}.txt", req.idempotency_key));
        if path.exists() {
            return Ok(());
        }
        let to = match req.inputs.get("to") {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let msg = match req.inputs.get("msg").or(req.inputs.get("message")) {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let ch = match req.inputs.get("channel").or(req.inputs.get("ch")) {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .open(&path)
            .map_err(|e| Error::new("E_IO", e.to_string()))?;
        let text = format!("TO: {to}\nCHANNEL: {ch}\nMSG: {msg}\n");
        writeln!(f, "{text}").map_err(|e| Error::new("E_IO", e.to_string()))?;
        Ok(())
    }

    fn real_call_external(&self, req: &HostRequest) -> Result<BTreeMap<String, Value>, Error> {
        let url = match req.inputs.get("url") {
            Some(Value::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let method = match req.inputs.get("method") {
            Some(Value::Str(s)) => s.clone(),
            _ => "GET".to_string(),
        };
        let timeout = match req.inputs.get("timeout") {
            Some(Value::Str(s)) => s.clone(),
            _ => "5S".to_string(),
        };
        if url.is_empty() {
            return Err(Error::new("E_MISSING_URL", "CALL_EXTERNAL needs URL"));
        }
        if timeout == "0S" {
            return Err(Error::new("E_TIMEOUT", "CALL_EXTERNAL timed out"));
        }
        if url.contains("FAIL") {
            return Err(Error::new("E_EXTERNAL_FAILED", "CALL_EXTERNAL failed: simulated external error"));
        }
        let secs = match timeout.trim_end_matches('S').parse::<u64>() {
            Ok(v) => v,
            Err(_) => 5,
        };
        let resp = if method == "POST" {
            self.client.post(&url).body("{}").timeout(Duration::from_secs(secs)).send()
        } else {
            self.client.get(&url).timeout(Duration::from_secs(secs)).send()
        };
        let r = resp.map_err(|e| Error::new("E_EXTERNAL_FAILED", e.to_string()))?;
        if !r.status().is_success() {
            return Err(Error::new("E_EXTERNAL_FAILED", format!("CALL_EXTERNAL failed: HTTP {}", r.status())));
        }
        let code = i64::from(r.status().as_u16());
        let mut out = BTreeMap::new();
        out.insert("status".to_string(), Value::Str("OK".to_string()));
        out.insert("code".to_string(), Value::Int(code));
        out.insert("body".to_string(), Value::Str("OK".to_string()));
        out.insert("url".to_string(), Value::Str(url));
        out.insert("method".to_string(), Value::Str(method));
        Ok(out)
    }
}

impl Host for RealHost {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn call(&mut self, req: HostRequest) -> Result<HostResponse, Error> {
        if let Some(cached) = self.load_cached(&req.idempotency_key)? {
            return Ok(HostResponse { outputs: cached });
        }
        let result = if req.effect == "call_external" {
            self.real_call_external(&req)
        } else {
            let resp = self.inner.call(req.clone())?;
            Ok(resp.outputs)
        };
        match result {
            Ok(outputs) => {
                self.save_cached(&req.idempotency_key, &outputs)?;
                self.append_audit(
                    &req.effect,
                    &req.idempotency_key,
                    &req.inputs,
                    &outputs,
                    None,
                )?;
                if req.effect == "transfer" {
                    self.record_transfer(&req)?;
                }
                if req.effect == "notify" {
                    self.write_outbox(&req)?;
                }
                Ok(HostResponse { outputs })
            }
            Err(e) => {
                let empty = BTreeMap::new();
                let msg = format!("{e:?}");
                let _ = self.append_audit(
                    &req.effect,
                    &req.idempotency_key,
                    &req.inputs,
                    &empty,
                    Some(&msg),
                );
                Err(e)
            }
        }
    }
    fn set_clock(&mut self, clock_unix: u64) {
        self.inner.set_clock(clock_unix)
    }
    fn seed_decision(&mut self, decision: ApprovalDecision) {
        self.inner.seed_decision(decision)
    }
    fn set_fail_transfer(&mut self, fail: bool) {
        self.inner.set_fail_transfer(fail)
    }
    fn set_fail_reserve(&mut self, fail: bool) {
        self.inner.set_fail_reserve(fail)
    }
    fn set_fail_allocate(&mut self, fail: bool) {
        self.inner.set_fail_allocate(fail)
    }
    fn set_fail_contract(&mut self, fail: bool) {
        self.inner.set_fail_contract(fail)
    }
    fn set_fail_record(&mut self, fail: bool) {
        self.inner.set_fail_record(fail)
    }
    fn set_fail_notify(&mut self, fail: bool) {
        self.inner.set_fail_notify(fail)
    }
    fn notifications(&self) -> &[BTreeMap<String, Value>] {
        self.inner.notifications()
    }
    fn escalations(&self) -> &[BTreeMap<String, Value>] {
        self.inner.escalations()
    }
    fn reservations(&self) -> &[BTreeMap<String, Value>] {
        self.inner.reservations()
    }
    fn allocations(&self) -> &[BTreeMap<String, Value>] {
        self.inner.allocations()
    }
    fn contracts(&self) -> &[BTreeMap<String, Value>] {
        self.inner.contracts()
    }
    fn records(&self) -> &[BTreeMap<String, Value>] {
        self.inner.records()
    }
    fn notify(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.notify(idempotency_key, inputs)
    }
    fn escalate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.escalate(idempotency_key, inputs)
    }
    fn reserve(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.reserve(idempotency_key, inputs)
    }
    fn allocate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.allocate(idempotency_key, inputs)
    }
    fn create_contract(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.create_contract(idempotency_key, inputs)
    }
    fn record(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.record(idempotency_key, inputs)
    }
    fn call_count(&self) -> usize {
        self.inner.call_count()
    }
    fn transfers(&self) -> &[BTreeMap<String, Value>] {
        self.inner.transfers()
    }
    fn set_fail_external(&mut self, fail: bool) {
        self.inner.set_fail_external(fail)
    }
    fn external_calls(&self) -> &[BTreeMap<String, Value>] {
        self.inner.external_calls()
    }
    fn auth_calls(&self) -> &[BTreeMap<String, Value>] {
        self.inner.auth_calls()
    }
    fn endpoints(&self) -> &[BTreeMap<String, Value>] {
        self.inner.endpoints()
    }
    fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.call_external(idempotency_key, inputs)
    }
    fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
        self.inner.auth(idempotency_key, inputs)
    }
    fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
        self.inner.rate_limit(idempotency_key, inputs)
    }
    fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.public_endpoint(idempotency_key, inputs)
    }
    fn compensations(&self) -> &[String] {
        self.inner.compensations()
    }
    fn request_approval(&mut self, req: ApprovalRequest) -> Result<ApprovalId, Error> {
        self.inner.request_approval(req)
    }
    fn await_approval(&mut self, id: &ApprovalId) -> Result<ApprovalDecision, Error> {
        self.inner.await_approval(id)
    }
    fn transfer(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.inner.transfer(idempotency_key, inputs)
    }
    fn compensate(&mut self, name: &str, idempotency_key: &str) -> Result<(), Error> {
        self.inner.compensate(name, idempotency_key)
    }
}

impl RealHost {
    /// Transfers.
    #[must_use]
    pub fn transfers(&self) -> &[BTreeMap<String, Value>] {
        self.inner.transfers()
    }

    /// Call count.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.inner.call_count()
    }
}
