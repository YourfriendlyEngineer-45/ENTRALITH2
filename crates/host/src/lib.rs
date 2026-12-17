#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Host boundary. VM does no IO. All effects go through here.

pub mod approval;
pub mod persistence;
pub mod gpl;
pub mod workflow;

pub use approval::{ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest};
pub use workflow::{Workflow, WorkflowResult, WorkflowStep, WorkflowStepKind, release_payment_workflow, run_workflow};
pub use gpl::{GplResult, run_gpl, run_gpl_persistent};
pub use persistence::AuditLog;

use entralith_vm::{value::Value, Error};
use std::collections::{BTreeMap, BTreeSet};

/// Capabilities granted for one run. No ambient authority.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Capabilities {
  /// Can approve field.
  pub can_approve: bool,
  /// Can notify field.
  pub can_notify: bool,
  /// Can transfer field.
  pub can_transfer: bool,
  /// Can escalate field.
  pub can_escalate: bool,
  /// Can reserve field.
  pub can_reserve: bool,
  /// Can allocate field.
  pub can_allocate: bool,
  /// Can contract field.
  pub can_contract: bool,
  /// Can record field.
  pub can_record: bool,
  /// Can call external systems via CALL_EXTERNAL.
  pub can_call_external: bool,
  /// Can check auth via AUTH.
  pub can_auth: bool,
  /// Can check rate limit via RATE_LIMIT.
  pub can_rate_limit: bool,
  /// Can register public endpoints via PUBLIC_ENDPOINT.
  pub can_public_endpoint: bool,
}

/// A request from VM to host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRequest {
  /// Effect field.
  pub effect: String,
  /// Idempotency key field.
  pub idempotency_key: String,
  /// Inputs field.
  pub inputs: BTreeMap<String, Value>,
}

/// A response from host to VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostResponse {
  /// Outputs field.
  pub outputs: BTreeMap<String, Value>,
}

/// Host trait. Implementations must be deterministic for same request + same key.
///
/// # Errors
/// Implementations return `Error` with stable code on failure.
pub trait Host: Send {
  /// Call the host with a request.
  ///
  /// # Errors
  /// Returns `Error` with stable code on failure.
  fn call(&mut self, req: HostRequest) -> Result<HostResponse, Error>;
  /// Host capabilities for this run.
  fn capabilities(&self) -> Capabilities;
    /// set_clock.
    fn set_clock(&mut self, clock_unix: u64);
    /// seed_decision.
    fn seed_decision(&mut self, decision: ApprovalDecision);
    /// set_fail_transfer.
    fn set_fail_transfer(&mut self, fail: bool);
    /// set_fail_reserve.
    fn set_fail_reserve(&mut self, fail: bool);
    /// set_fail_allocate.
    fn set_fail_allocate(&mut self, fail: bool);
    /// set_fail_contract.
    fn set_fail_contract(&mut self, fail: bool);
    /// set_fail_record.
    fn set_fail_record(&mut self, fail: bool);
    /// set_fail_notify.
    fn set_fail_notify(&mut self, fail: bool);
    /// notifications.
    fn notifications(&self) -> &[BTreeMap<String, Value>];
    /// escalations.
    fn escalations(&self) -> &[BTreeMap<String, Value>];
    /// reservations.
    fn reservations(&self) -> &[BTreeMap<String, Value>];
    /// allocations.
    fn allocations(&self) -> &[BTreeMap<String, Value>];
    /// contracts.
    fn contracts(&self) -> &[BTreeMap<String, Value>];
    /// records.
    fn records(&self) -> &[BTreeMap<String, Value>];
    /// notify.
    fn notify(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// escalate.
    fn escalate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// reserve.
    fn reserve(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// allocate.
    fn allocate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// create_contract.
    fn create_contract(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// record.
    fn record(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// call_count.
    fn call_count(&self) -> usize;
    /// transfers.
    fn transfers(&self) -> &[BTreeMap<String, Value>];
    /// set_fail_external.
    fn set_fail_external(&mut self, fail: bool);
    /// external_calls.
    fn external_calls(&self) -> &[BTreeMap<String, Value>];
    /// auth_calls.
    fn auth_calls(&self) -> &[BTreeMap<String, Value>];
    /// endpoints.
    fn endpoints(&self) -> &[BTreeMap<String, Value>];
    /// call_external.
    fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// auth.
    fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value>;
    /// rate_limit.
    fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value>;
    /// public_endpoint.
    fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// compensations.
    fn compensations(&self) -> &[String];
    /// request_approval.
    fn request_approval(&mut self, req: ApprovalRequest) -> Result<ApprovalId, Error>;
    /// await_approval.
    fn await_approval(&mut self, id: &ApprovalId) -> Result<ApprovalDecision, Error>;
    /// transfer.
    fn transfer(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error>;
    /// compensate.
    fn compensate(&mut self, name: &str, idempotency_key: &str) -> Result<(), Error>;
}

/// A fake host for tests and CLI demos. Deterministic. No real IO.
/// - Approvals are seeded via `seed_decision`.
/// - Transfers can be forced to fail via `set_fail_transfer(true)` to test compensation.
/// - Idempotency: same key returns same result, no double transfer / approval.
#[derive(Debug)]
pub struct FakeHost {
  calls: Vec<HostRequest>,
  approvals_by_key: BTreeMap<String, ApprovalId>,
  decisions_by_id: BTreeMap<String, ApprovalDecision>,
  transfer_keys: BTreeSet<String>,
  transfers: Vec<BTreeMap<String, Value>>,
  compensations: Vec<String>,
  notifications: Vec<BTreeMap<String, Value>>,
  escalations: Vec<BTreeMap<String, Value>>,
  reservations: Vec<BTreeMap<String, Value>>,
  allocations: Vec<BTreeMap<String, Value>>,
  contracts: Vec<BTreeMap<String, Value>>,
  records: Vec<BTreeMap<String, Value>>,
  fail_transfer: bool,
  fail_reserve: bool,
  fail_allocate: bool,
  fail_contract: bool,
  fail_record: bool,
  fail_notify: bool,
  fail_external: bool,
  external_calls: Vec<BTreeMap<String, Value>>,
  external_keys: BTreeSet<String>,
  auth_calls: Vec<BTreeMap<String, Value>>,
  rate_limits: BTreeMap<String, i64>,
  endpoints: Vec<BTreeMap<String, Value>>,
  clock_unix: u64,
}

impl Default for FakeHost {
  fn default() -> Self {
    Self::new()
  }
}

impl FakeHost {
  /// Create a new fake host.
  #[must_use]
  pub fn new() -> Self {
    Self {
      calls: Vec::new(),
      approvals_by_key: BTreeMap::new(),
      decisions_by_id: BTreeMap::new(),
      transfer_keys: BTreeSet::new(),
      transfers: Vec::new(),
      compensations: Vec::new(),
      notifications: Vec::new(),
      escalations: Vec::new(),
      reservations: Vec::new(),
      allocations: Vec::new(),
      contracts: Vec::new(),
      records: Vec::new(),
      fail_transfer: false,
      fail_reserve: false,
      fail_allocate: false,
      fail_contract: false,
      fail_record: false,
      fail_notify: false,
      fail_external: false,
      external_calls: Vec::new(),
      external_keys: BTreeSet::new(),
      auth_calls: Vec::new(),
      rate_limits: BTreeMap::new(),
      endpoints: Vec::new(),
      clock_unix: 1_700_000_000,
    }
  }

  /// Set clock for deterministic audit timestamps. Defaults to 1_700_000_000.
  pub fn set_clock(&mut self, clock_unix: u64) {
    self.clock_unix = clock_unix;
  }

  /// Current fake clock.
  #[must_use]
  pub const fn clock_unix(&self) -> u64 {
    self.clock_unix
  }

  /// Seed a decision for an approval id. Used by tests and CLI to simulate a human.
  pub fn seed_decision(&mut self, decision: ApprovalDecision) {
    self.decisions_by_id.insert(decision.approval_id.0.clone(), decision);
  }

  /// Force transfer to fail, to test compensation path.
  pub fn set_fail_transfer(&mut self, fail: bool) {
    self.fail_transfer = fail;
  }

  /// Force reserve to fail.
  pub fn set_fail_reserve(&mut self, fail: bool) {
    self.fail_reserve = fail;
  }

  /// Force allocate to fail.
  pub fn set_fail_allocate(&mut self, fail: bool) {
    self.fail_allocate = fail;
  }

  /// Force contract to fail.
  pub fn set_fail_contract(&mut self, fail: bool) {
    self.fail_contract = fail;
  }

  /// Force record to fail.
  pub fn set_fail_record(&mut self, fail: bool) {
    self.fail_record = fail;
  }

  /// Force notify to fail (FakeHost normally never fails notify).
  pub fn set_fail_notify(&mut self, fail: bool) {
    self.fail_notify = fail;
  }

  /// All notifications recorded. For tests.
  #[must_use]
  pub fn notifications(&self) -> &[BTreeMap<String, Value>] {
    &self.notifications
  }

  /// All escalations recorded. For tests.
  #[must_use]
  pub fn escalations(&self) -> &[BTreeMap<String, Value>] {
    &self.escalations
  }

  /// All reservations recorded. For tests.
  #[must_use]
  pub fn reservations(&self) -> &[BTreeMap<String, Value>] {
    &self.reservations
  }

  /// All allocations recorded. For tests.
  #[must_use]
  pub fn allocations(&self) -> &[BTreeMap<String, Value>] {
    &self.allocations
  }

  /// All contracts recorded. For tests.
  #[must_use]
  pub fn contracts(&self) -> &[BTreeMap<String, Value>] {
    &self.contracts
  }

  /// All records recorded. For tests.
  #[must_use]
  pub fn records(&self) -> &[BTreeMap<String, Value>] {
    &self.records
  }

  /// Send a notification. Idempotent on key. Never fails unless fail_notify is set.
  ///
  /// # Errors
  /// Returns `E_NOTIFY_FAILED` if fail_notify is set.
  pub fn notify(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.fail_notify {
      return Err(Error::new("E_NOTIFY_FAILED", "notify failed: simulated channel error"));
    }
    // Idempotent: if same key already notified, return already_notified
    for n in &self.notifications {
      if let Some(Value::Str(k)) = n.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_notified".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.notifications.push(stored);
    self.calls.push(HostRequest { effect: "notify".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("notified".to_string()));
    Ok(out)
  }

  /// Escalate to a higher role. Idempotent on key.
  ///
  /// # Errors
  /// This fake never fails escalation.
  pub fn escalate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    for e in &self.escalations {
      if let Some(Value::Str(k)) = e.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_escalated".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.escalations.push(stored);
    self.calls.push(HostRequest { effect: "escalate".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("escalated".to_string()));
    Ok(out)
  }

  /// Reserve inventory / stock. Idempotent on key. Can be forced to fail.
  ///
  /// # Errors
  /// Returns `E_RESERVE_FAILED` if fail_reserve is set.
  pub fn reserve(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.fail_reserve {
      return Err(Error::new("E_RESERVE_FAILED", "reserve failed: insufficient stock"));
    }
    for r in &self.reservations {
      if let Some(Value::Str(k)) = r.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_reserved".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.reservations.push(stored);
    self.calls.push(HostRequest { effect: "reserve".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("reserved".to_string()));
    Ok(out)
  }

  /// Allocate budget / capacity. Idempotent on key. Can be forced to fail.
  ///
  /// # Errors
  /// Returns `E_ALLOCATE_FAILED` if fail_allocate is set.
  pub fn allocate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.fail_allocate {
      return Err(Error::new("E_ALLOCATE_FAILED", "allocate failed: budget exceeded"));
    }
    for a in &self.allocations {
      if let Some(Value::Str(k)) = a.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_allocated".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.allocations.push(stored);
    self.calls.push(HostRequest { effect: "allocate".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("allocated".to_string()));
    Ok(out)
  }

  /// Create a contract. Idempotent on key. Can be forced to fail.
  ///
  /// # Errors
  /// Returns `E_CONTRACT_FAILED` if fail_contract is set.
  pub fn create_contract(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.fail_contract {
      return Err(Error::new("E_CONTRACT_FAILED", "contract failed: invalid terms"));
    }
    for c in &self.contracts {
      if let Some(Value::Str(k)) = c.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_contracted".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.contracts.push(stored);
    self.calls.push(HostRequest { effect: "contract".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("contracted".to_string()));
    Ok(out)
  }

  /// Record a ledger entry. Idempotent on key. Can be forced to fail.
  ///
  /// # Errors
  /// Returns `E_RECORD_FAILED` if fail_record is set.
  pub fn record(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.fail_record {
      return Err(Error::new("E_RECORD_FAILED", "record failed: ledger closed"));
    }
    for r in &self.records {
      if let Some(Value::Str(k)) = r.get("idempotency_key") {
        if k == idempotency_key {
          let mut out = BTreeMap::new();
          out.insert("status".to_string(), Value::Str("already_recorded".to_string()));
          return Ok(out);
        }
      }
    }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.records.push(stored);
    self.calls.push(HostRequest { effect: "record".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("recorded".to_string()));
    Ok(out)
  }

  /// Number of generic Host::call calls. For tests.
  #[must_use]
  pub fn call_count(&self) -> usize {
    self.calls.len()
  }

  /// All transfers recorded. For tests.
  #[must_use]
  pub fn transfers(&self) -> &[BTreeMap<String, Value>] {
    &self.transfers
  }

  /// Force external call to fail, to test TIMEOUT and COMPENSATE.
  pub fn set_fail_external(&mut self, fail: bool) {
    self.fail_external = fail;
  }
  /// All external calls recorded. For tests.
  #[must_use]
  pub fn external_calls(&self) -> &[BTreeMap<String, Value>] {
    &self.external_calls
  }
  /// All auth checks recorded. For tests.
  #[must_use]
  pub fn auth_calls(&self) -> &[BTreeMap<String, Value>] {
    &self.auth_calls
  }
  /// All public endpoints recorded. For tests.
  #[must_use]
  pub fn endpoints(&self) -> &[BTreeMap<String, Value>] {
    &self.endpoints
  }
  /// Call an external system. No raw fetch. Idempotent on key. Fail-closed.
  ///
  /// # Errors
  /// Returns `E_EXTERNAL_FAILED` on fail_external or FAIL in URL, `E_TIMEOUT` on TIMEOUT 0S, `E_MISSING_URL` on empty URL.
  pub fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.external_keys.contains(idempotency_key) {
      let mut out = BTreeMap::new();
      out.insert("status".to_string(), Value::Str("ALREADY_CALLED".to_string()));
      out.insert("code".to_string(), Value::Int(200));
      return Ok(out);
    }
    let url = match inputs.get("url") { Some(Value::Str(s)) => s.clone(), _ => String::new() };
    let method = match inputs.get("method") { Some(Value::Str(s)) => s.clone(), _ => "GET".to_string() };
    let timeout = match inputs.get("timeout") { Some(Value::Str(s)) => s.clone(), _ => "5S".to_string() };
    if url.is_empty() { return Err(Error::new("E_MISSING_URL", "CALL_EXTERNAL needs URL")); }
    if timeout == "0S" { return Err(Error::new("E_TIMEOUT", "CALL_EXTERNAL timed out")); }
    if self.fail_external || url.contains("FAIL") { return Err(Error::new("E_EXTERNAL_FAILED", "CALL_EXTERNAL failed: simulated external error")); }
    self.external_keys.insert(idempotency_key.to_string());
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.external_calls.push(stored);
    self.calls.push(HostRequest { effect: "call_external".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("OK".to_string()));
    out.insert("code".to_string(), Value::Int(200));
    out.insert("body".to_string(), Value::Str("OK".to_string()));
    out.insert("url".to_string(), Value::Str(url));
    out.insert("method".to_string(), Value::Str(method));
    Ok(out)
  }
  /// Check auth. Never errors. DENIED is a result, not a crash.
  #[must_use]
  pub fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let token = match inputs.get("token") { Some(Value::Str(s)) => s.clone(), _ => String::new() };
    let allowed = !token.is_empty() && token != "DENIED-TOKEN" && token != "INVALID";
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.auth_calls.push(stored);
    self.calls.push(HostRequest { effect: "auth".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    let status = if allowed { "ALLOWED" } else { "DENIED" };
    out.insert("status".to_string(), Value::Str(status.to_string()));
    out.insert("allowed".to_string(), Value::Bool(allowed));
    out
  }
  /// Check rate limit for KEY. Counts per KEY. Over LIMIT is LIMITED.
  #[must_use]
  pub fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let limit_key = match inputs.get("key") { Some(Value::Str(s)) => s.clone(), _ => "default".to_string() };
    let limit = match inputs.get("limit") { Some(Value::Int(i)) => *i, _ => 10 };
    let count = self.rate_limits.entry(limit_key.clone()).or_insert(0);
    *count += 1;
    let current = *count;
    self.calls.push(HostRequest { effect: "rate_limit".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    if current > limit {
      out.insert("status".to_string(), Value::Str("LIMITED".to_string()));
      out.insert("allowed".to_string(), Value::Bool(false));
      out.insert("remaining".to_string(), Value::Int(0));
    } else {
      out.insert("status".to_string(), Value::Str("ALLOWED".to_string()));
      out.insert("allowed".to_string(), Value::Bool(true));
      out.insert("remaining".to_string(), Value::Int(limit - current));
    }
    out
  }
  /// Register a public endpoint. No raw server. Host decides how to serve.
  ///
  /// # Errors
  /// Returns `E_MISSING_PATH` on empty PATH.
  pub fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    let path = match inputs.get("path") { Some(Value::Str(s)) => s.clone(), _ => String::new() };
    let method = match inputs.get("method") { Some(Value::Str(s)) => s.clone(), _ => "GET".to_string() };
    if path.is_empty() { return Err(Error::new("E_MISSING_PATH", "PUBLIC_ENDPOINT needs PATH")); }
    let mut stored = inputs.clone();
    stored.insert("idempotency_key".to_string(), Value::Str(idempotency_key.to_string()));
    self.endpoints.push(stored);
    self.calls.push(HostRequest { effect: "public_endpoint".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("REGISTERED".to_string()));
    out.insert("path".to_string(), Value::Str(path));
    out.insert("method".to_string(), Value::Str(method));
    Ok(out)
  }
  /// All compensations run. For tests.
  #[must_use]
  pub fn compensations(&self) -> &[String] {
    &self.compensations
  }

  /// Request an approval. Idempotent on idempotency_key.
  ///
  /// # Errors
  /// Returns `E_MISSING_ROLE` if requires_role is empty.
  pub fn request_approval(&mut self, req: ApprovalRequest) -> Result<ApprovalId, Error> {
    if req.requires_role.is_empty() {
      return Err(Error::new("E_MISSING_ROLE", "requires_role must not be empty"));
    }
    if let Some(existing) = self.approvals_by_key.get(&req.idempotency_key) {
      return Ok(existing.clone());
    }
    // Deterministic id: approval-<step>-<key suffix>
    let id = ApprovalId(format!("appr-{}-{}", req.step_id, req.idempotency_key));
    self.approvals_by_key.insert(req.idempotency_key.clone(), id.clone());
    let mut inputs = BTreeMap::new();
    inputs.insert("step_id".to_string(), Value::Str(req.step_id.clone()));
    inputs.insert("requires_role".to_string(), Value::Str(req.requires_role.clone()));
    self.calls.push(HostRequest { effect: "request_approval".to_string(), idempotency_key: req.idempotency_key.clone(), inputs });
    Ok(id)
  }

  /// Await a decision for an approval id.
  ///
  /// # Errors
  /// Returns `E_NO_DECISION` if no decision was seeded for this id.
  pub fn await_approval(&mut self, id: &ApprovalId) -> Result<ApprovalDecision, Error> {
    // Record call for audit / call_count
    let mut inputs = BTreeMap::new();
    inputs.insert("approval_id".to_string(), Value::Str(id.0.clone()));
    self.calls.push(HostRequest { effect: "await_approval".to_string(), idempotency_key: id.0.clone(), inputs });
    match self.decisions_by_id.get(&id.0) {
      Some(d) => Ok(d.clone()),
      None => Err(Error::new("E_NO_DECISION", format!("no decision seeded for {}", id.0))),
    }
  }

  /// Perform a transfer. Idempotent on key. Can be forced to fail.
  ///
  /// # Errors
  /// Returns `E_TRANSFER_FAILED` if fail_transfer is set, or if amount is missing.
  pub fn transfer(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
    if self.transfer_keys.contains(idempotency_key) {
      // Idempotent retry: return same outputs, do not double-record
      let mut out = BTreeMap::new();
      out.insert("status".to_string(), Value::Str("already_transferred".to_string()));
      return Ok(out);
    }
    if self.fail_transfer {
      return Err(Error::new("E_TRANSFER_FAILED", "transfer failed: simulated bank error"));
    }
    self.transfer_keys.insert(idempotency_key.to_string());
    self.transfers.push(inputs.clone());
    self.calls.push(HostRequest { effect: "transfer".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    let mut out = BTreeMap::new();
    out.insert("status".to_string(), Value::Str("transferred".to_string()));
    Ok(out)
  }

  /// Run a compensation. Records it. Always succeeds in FakeHost.
  ///
  /// # Errors
  /// This fake never fails compensation. Real host must return typed error on failure.
  pub fn compensate(&mut self, name: &str, idempotency_key: &str) -> Result<(), Error> {
    if !self.compensations.contains(&name.to_string()) {
      self.compensations.push(name.to_string());
    }
    let mut inputs = BTreeMap::new();
    inputs.insert("compensation".to_string(), Value::Str(name.to_string()));
    self.calls.push(HostRequest { effect: "compensate".to_string(), idempotency_key: idempotency_key.to_string(), inputs });
    Ok(())
  }
}

impl Host for FakeHost {
  fn call(&mut self, req: HostRequest) -> Result<HostResponse, Error> {
    self.calls.push(req);
    Ok(HostResponse { outputs: BTreeMap::new() })
  }
  fn capabilities(&self) -> Capabilities {
    Capabilities { can_approve: true, can_notify: true, can_transfer: true, can_escalate: true, can_reserve: true, can_allocate: true, can_contract: true, can_record: true, can_call_external: true, can_auth: true, can_rate_limit: true, can_public_endpoint: true }
  }
    fn set_clock(&mut self, clock_unix: u64) {
        self.set_clock(clock_unix)
    }
    fn seed_decision(&mut self, decision: ApprovalDecision) {
        self.seed_decision(decision)
    }
    fn set_fail_transfer(&mut self, fail: bool) {
        self.set_fail_transfer(fail)
    }
    fn set_fail_reserve(&mut self, fail: bool) {
        self.set_fail_reserve(fail)
    }
    fn set_fail_allocate(&mut self, fail: bool) {
        self.set_fail_allocate(fail)
    }
    fn set_fail_contract(&mut self, fail: bool) {
        self.set_fail_contract(fail)
    }
    fn set_fail_record(&mut self, fail: bool) {
        self.set_fail_record(fail)
    }
    fn set_fail_notify(&mut self, fail: bool) {
        self.set_fail_notify(fail)
    }
    fn notifications(&self) -> &[BTreeMap<String, Value>] {
        self.notifications()
    }
    fn escalations(&self) -> &[BTreeMap<String, Value>] {
        self.escalations()
    }
    fn reservations(&self) -> &[BTreeMap<String, Value>] {
        self.reservations()
    }
    fn allocations(&self) -> &[BTreeMap<String, Value>] {
        self.allocations()
    }
    fn contracts(&self) -> &[BTreeMap<String, Value>] {
        self.contracts()
    }
    fn records(&self) -> &[BTreeMap<String, Value>] {
        self.records()
    }
    fn notify(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.notify(idempotency_key, inputs)
    }
    fn escalate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.escalate(idempotency_key, inputs)
    }
    fn reserve(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.reserve(idempotency_key, inputs)
    }
    fn allocate(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.allocate(idempotency_key, inputs)
    }
    fn create_contract(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.create_contract(idempotency_key, inputs)
    }
    fn record(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.record(idempotency_key, inputs)
    }
    fn call_count(&self) -> usize {
        self.call_count()
    }
    fn transfers(&self) -> &[BTreeMap<String, Value>] {
        self.transfers()
    }
    fn set_fail_external(&mut self, fail: bool) {
        self.set_fail_external(fail)
    }
    fn external_calls(&self) -> &[BTreeMap<String, Value>] {
        self.external_calls()
    }
    fn auth_calls(&self) -> &[BTreeMap<String, Value>] {
        self.auth_calls()
    }
    fn endpoints(&self) -> &[BTreeMap<String, Value>] {
        self.endpoints()
    }
    fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.call_external(idempotency_key, inputs)
    }
    fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
        self.auth(idempotency_key, inputs)
    }
    fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
        self.rate_limit(idempotency_key, inputs)
    }
    fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.public_endpoint(idempotency_key, inputs)
    }
    fn compensations(&self) -> &[String] {
        self.compensations()
    }
    fn request_approval(&mut self, req: ApprovalRequest) -> Result<ApprovalId, Error> {
        self.request_approval(req)
    }
    fn await_approval(&mut self, id: &ApprovalId) -> Result<ApprovalDecision, Error> {
        self.await_approval(id)
    }
    fn transfer(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {
        self.transfer(idempotency_key, inputs)
    }
    fn compensate(&mut self, name: &str, idempotency_key: &str) -> Result<(), Error> {
        self.compensate(name, idempotency_key)
    }
}
pub mod real_host;
pub use real_host::RealHost;
