#!/usr/bin/env python3
"""fix_persistence.py - Add Persistence (1): audit on disk, idempotency on disk, crash recovery.
Creates crates/host/src/persistence.rs, exports it, adds Decimal::scale + Date getters to vm value.rs.
No serde, no external crates. One file is truth: audit.log. Idempotency rebuilt from it.
Run: python3 fix_persistence.py  (from ~/entralith)
Then: cargo test --workspace persistence
"""
import pathlib, sys
repo = pathlib.Path.cwd()
if not (repo / "Cargo.toml").exists():
    print("ERROR: run from ~/entralith")
    sys.exit(1)

# --- 1. vm value.rs getters ---
p = repo / "crates/vm/src/value.rs"
t = p.read_text()
if "pub const fn scale(&self)" not in t:
    old = "  /// Scaled integer value.\n  #[must_use]\n  pub const fn scaled(&self) -> i128 {\n    self.scaled\n  }"
    new = "  /// Scaled integer value.\n  #[must_use]\n  pub const fn scaled(&self) -> i128 {\n    self.scaled\n  }\n  /// Scale, e.g. 2 for cents.\n  #[must_use]\n  pub const fn scale(&self) -> u32 {\n    self.scale\n  }"
    assert old in t, "value.rs Decimal scaled() not found"
    t = t.replace(old, new, 1)
    print("value.rs: added Decimal::scale")
else:
    print("value.rs: Decimal::scale already present")
if "pub const fn year(&self)" not in t:
    old2 = "  /// Create a date with validation."
    new2 = "  /// Year.\n  #[must_use]\n  pub const fn year(&self) -> u32 {\n    self.year\n  }\n  /// Month, 1..=12.\n  #[must_use]\n  pub const fn month(&self) -> u32 {\n    self.month\n  }\n  /// Day, 1..=31.\n  #[must_use]\n  pub const fn day(&self) -> u32 {\n    self.day\n  }\n  /// Create a date with validation."
    assert old2 in t, "value.rs Date::new not found"
    t = t.replace(old2, new2, 1)
    print("value.rs: added Date getters")
else:
    print("value.rs: Date getters already present")
p.write_text(t)

# --- 2. host persistence.rs ---
p2 = repo / "crates/host/src/persistence.rs"
persistence_rs = r'''//! Persistence (1): audit file on disk, idempotency on disk, crash recovery.
//!
//! One file is the truth: `audit.log`. One line per audit event.
//! Idempotency is rebuilt from that file on open, so a crash before
//! returning never causes a double transfer. Fail-closed: a corrupt
//! line stops loading, it is never silently skipped.
//!
//! Format (v1): `workflow|step|version|actor|timestamp|effect|key|error|inputs|outputs`
//! where `|` inside a field is escaped as `\|`, and maps are
//! `k=TYPE:value;k2=TYPE:value2` with the same escaping.
//! v1 supports Null, Bool, Int, Decimal, Str, Money, Date.
//! List and Map values are rejected fail-closed in v1.

use entralith_vm::{effect::AuditEvent, value::Value, Error};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::{File, OpenOptions},
  io::{BufRead, BufReader, Write},
  path::{Path, PathBuf},
};

/// Escape `|`, `;`, `=`, `,`, `:`, `[`, `]`, `{`, `}`, `\`, newline.
/// The result never contains an unescaped `|` or `;`.
#[must_use]
fn escape(input: &str) -> String {
  let mut out = String::with_capacity(input.len());
  for c in input.chars() {
    match c {
      '\\' => out.push_str("\\\\"),
      '|' => out.push_str("\\|"),
      ';' => out.push_str("\\;"),
      '=' => out.push_str("\\="),
      ',' => out.push_str("\\,"),
      ':' => out.push_str("\\:"),
      '[' => out.push_str("\\["),
      ']' => out.push_str("\\]"),
      '{' => out.push_str("\\{"),
      '}' => out.push_str("\\}"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      _ => out.push(c),
    }
  }
  out
}

/// Reverse [`escape`].
///
/// # Errors
/// Returns `E_AUDIT_CORRUPT` on trailing `\` or unknown escape.
fn unescape(input: &str) -> Result<String, Error> {
  let mut out = String::with_capacity(input.len());
  let mut chars = input.chars();
  while let Some(c) = chars.next() {
    if c != '\\' {
      out.push(c);
      continue;
    }
    let next = chars.next().ok_or_else(|| Error::new("E_AUDIT_CORRUPT", "trailing backslash in audit file"))?;
    match next {
      '\\' => out.push('\\'),
      '|' => out.push('|'),
      ';' => out.push(';'),
      '=' => out.push('='),
      ',' => out.push(','),
      ':' => out.push(':'),
      '[' => out.push('['),
      ']' => out.push(']'),
      '{' => out.push('{'),
      '}' => out.push('}'),
      'n' => out.push('\n'),
      'r' => out.push('\r'),
      _ => return Err(Error::new("E_AUDIT_CORRUPT", format!("unknown escape: \\{next}"))),
    }
  }
  Ok(out)
}

/// Split on `delim` that is not escaped. Escapes are kept, so the
/// caller can [`unescape`] each piece.
#[must_use]
fn split_unescaped(input: &str, delim: char) -> Vec<String> {
  let mut parts: Vec<String> = Vec::new();
  let mut cur = String::new();
  let mut escaped = false;
  for c in input.chars() {
    if escaped {
      cur.push('\\');
      cur.push(c);
      escaped = false;
      continue;
    }
    if c == '\\' {
      escaped = true;
      continue;
    }
    if c == delim {
      parts.push(std::mem::take(&mut cur));
    } else {
      cur.push(c);
    }
  }
  if escaped {
    cur.push('\\');
  }
  parts.push(cur);
  parts
}

/// Encode one [`Value`] as `TYPE:payload`. List/Map are rejected.
///
/// # Errors
/// Returns `E_AUDIT_UNSUPPORTED_VALUE` for List/Map in v1.
fn encode_value(value: &Value) -> Result<String, Error> {
  match value {
    Value::Null => Ok("N".to_string()),
    Value::Bool(b) => Ok(format!("B:{}", u8::from(*b))),
    Value::Int(i) => Ok(format!("I:{i}")),
    Value::Decimal(d) => Ok(format!("D:{}:{}", d.scaled(), d.scale())),
    Value::Str(s) => Ok(format!("S:{}", escape(s))),
    Value::Money(m) => Ok(format!("M:{}:{}", m.minor(), escape(m.currency()))),
    Value::Date(d) => Ok(format!("DT:{}-{}-{}", d.year(), d.month(), d.day())),
    Value::List(_) | Value::Map(_) => {
      Err(Error::new("E_AUDIT_UNSUPPORTED_VALUE", "List/Map not supported in audit v1, fail-closed"))
    }
  }
}

/// Decode one [`encode_value`] string.
///
/// # Errors
/// Returns `E_AUDIT_CORRUPT` on bad type, bad number, or bad escape.
fn decode_value(input: &str) -> Result<Value, Error> {
  let corrupt = |msg: &str| Error::new("E_AUDIT_CORRUPT", msg.to_string());
  if input == "N" {
    return Ok(Value::Null);
  }
  let (tag, rest) = input.split_once(':').ok_or_else(|| corrupt("value missing ':'"))?;
  match tag {
    "B" => match rest {
      "0" => Ok(Value::Bool(false)),
      "1" => Ok(Value::Bool(true)),
      _ => Err(corrupt("bad Bool")),
    },
    "I" => rest.parse::<i64>().map(Value::Int).map_err(|_| corrupt("bad Int")),
    "D" => {
      let parts = split_unescaped(rest, ':');
      if parts.len() != 2 {
        return Err(corrupt("bad Decimal"));
      }
      let scaled = parts[0].parse::<i128>().map_err(|_| corrupt("bad Decimal scaled"))?;
      let scale = parts[1].parse::<u32>().map_err(|_| corrupt("bad Decimal scale"))?;
      Ok(Value::Decimal(entralith_vm::value::Decimal::new(scaled, scale)))
    },
    "S" => Ok(Value::Str(unescape(rest)?)),
    "M" => {
      let parts = split_unescaped(rest, ':');
      if parts.len() != 2 {
        return Err(corrupt("bad Money"));
      }
      let minor = parts[0].parse::<i64>().map_err(|_| corrupt("bad Money minor"))?;
      let currency = unescape(&parts[1])?;
      let money = entralith_vm::value::Money::new(minor, currency).map_err(|_| corrupt("bad Money currency"))?;
      Ok(Value::Money(money))
    },
    "DT" => {
      let parts: Vec<&str> = rest.split('-').collect();
      if parts.len() != 3 {
        return Err(corrupt("bad Date"));
      }
      let year = parts[0].parse::<u32>().map_err(|_| corrupt("bad Date year"))?;
      let month = parts[1].parse::<u32>().map_err(|_| corrupt("bad Date month"))?;
      let day = parts[2].parse::<u32>().map_err(|_| corrupt("bad Date day"))?;
      let date = entralith_vm::value::Date::new(year, month, day).map_err(|_| corrupt("bad Date value"))?;
      Ok(Value::Date(date))
    },
    _ => Err(corrupt("unknown Value type")),
  }
}

/// Encode a map as `k=TYPE:value;k2=TYPE:value2`. Empty map is empty string.
///
/// # Errors
/// Returns the inner [`encode_value`] error for List/Map.
fn encode_map(map: &BTreeMap<String, Value>) -> Result<String, Error> {
  let mut parts: Vec<String> = Vec::new();
  for (k, v) in map {
    parts.push(format!("{}={}", escape(k), encode_value(v)?));
  }
  Ok(parts.join(";"))
}

/// Decode an [`encode_map`] string.
///
/// # Errors
/// Returns `E_AUDIT_CORRUPT` on bad `k=v` or bad value.
fn decode_map(input: &str) -> Result<BTreeMap<String, Value>, Error> {
  let mut out = BTreeMap::new();
  if input.is_empty() {
    return Ok(out);
  }
  for pair in split_unescaped(input, ';') {
    let kv = split_unescaped(&pair, '=');
    if kv.len() != 2 {
      return Err(Error::new("E_AUDIT_CORRUPT", "bad map pair in audit file"));
    }
    let key = unescape(&kv[0])?;
    let value = decode_value(&kv[1])?;
    out.insert(key, value);
  }
  Ok(out)
}

/// Encode one [`AuditEvent`] as one audit.log line, no trailing newline.
///
/// # Errors
/// Returns the inner [`encode_map`] error for List/Map values.
fn encode_audit_event(event: &AuditEvent) -> Result<String, Error> {
  let error = match &event.error_code { Some(code) => code.clone(), None => "-".to_string() };
  Ok(format!(
    "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
    escape(&event.workflow_id),
    escape(&event.step_id),
    event.program_version,
    escape(&event.actor),
    event.timestamp_unix,
    escape(&event.effect),
    escape(&event.idempotency_key),
    escape(&error),
    encode_map(&event.inputs)?,
    encode_map(&event.outputs)?,
  ))
}

/// Decode one audit.log line.
///
/// # Errors
/// Returns `E_AUDIT_CORRUPT` on wrong field count, bad number, or bad map.
fn decode_audit_line(line: &str) -> Result<AuditEvent, Error> {
  let corrupt = |msg: &str| Error::new("E_AUDIT_CORRUPT", msg.to_string());
  let parts = split_unescaped(line, '|');
  if parts.len() != 10 {
    return Err(corrupt("audit line must have 10 fields"));
  }
  let workflow_id = unescape(&parts[0])?;
  let step_id = unescape(&parts[1])?;
  let program_version = parts[2].parse::<u32>().map_err(|_| corrupt("bad program_version"))?;
  let actor = unescape(&parts[3])?;
  let timestamp_unix = parts[4].parse::<u64>().map_err(|_| corrupt("bad timestamp"))?;
  let effect = unescape(&parts[5])?;
  let idempotency_key = unescape(&parts[6])?;
  let error_raw = unescape(&parts[7])?;
  let error_code = if error_raw == "-" { None } else { Some(error_raw) };
  let inputs = decode_map(&parts[8])?;
  let outputs = decode_map(&parts[9])?;
  Ok(AuditEvent::new(workflow_id, step_id, program_version, actor, timestamp_unix, effect, idempotency_key, inputs, outputs, error_code))
}

/// Append-only audit log on disk. Idempotency is rebuilt from it.
#[derive(Debug)]
pub struct AuditLog {
  path: PathBuf,
  events: Vec<AuditEvent>,
  seen_keys: BTreeSet<String>,
}

impl AuditLog {
  /// Open `path`. If the file exists, load and replay it. If not, start empty.
  /// Corrupt lines fail-closed, they are never skipped.
  ///
  /// # Errors
  /// Returns `E_AUDIT_IO` on IO failure, `E_AUDIT_CORRUPT` on bad line.
  pub fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
    let path = path.into();
    let mut log = Self { path, events: Vec::new(), seen_keys: BTreeSet::new() };
    if !log.path.exists() {
      return Ok(log);
    }
    let file = File::open(&log.path).map_err(|e| Error::new("E_AUDIT_IO", format!("open audit.log failed: {e}")))?;
    let reader = BufReader::new(file);
    for line in reader.lines() {
      let line = line.map_err(|e| Error::new("E_AUDIT_IO", format!("read audit.log failed: {e}")))?;
      if line.trim().is_empty() {
        continue;
      }
      let event = decode_audit_line(&line)?;
      if event.error_code.is_none() {
        log.seen_keys.insert(event.idempotency_key.clone());
      }
      log.events.push(event);
    }
    Ok(log)
  }

  /// Path of the audit file.
  #[must_use]
  pub fn path(&self) -> &Path {
    &self.path
  }

  /// All loaded + appended events, in file order.
  #[must_use]
  pub fn events(&self) -> &[AuditEvent] {
    &self.events
  }

  /// Replay is just the events in order. Same as [`AuditLog::events`], named for crash recovery.
  #[must_use]
  pub fn replay(&self) -> Vec<AuditEvent> {
    self.events.clone()
  }

  /// True if `key` already completed successfully. Use before TRANSFER.
  #[must_use]
  pub fn has_key(&self, key: &str) -> bool {
    self.seen_keys.contains(key)
  }

  /// Count successful transfers in the log.
  #[must_use]
  pub fn transfer_count(&self) -> usize {
    self.events.iter().filter(|e| e.effect == "transfer" && e.error_code.is_none()).count()
  }

  /// Append one event to disk + memory. Fsyncs, so a crash after Ok never loses it.
  ///
  /// # Errors
  /// Returns `E_AUDIT_IO` on IO failure, or the encode error for List/Map.
  pub fn append(&mut self, event: &AuditEvent) -> Result<(), Error> {
    let line = encode_audit_event(event)?;
    let mut file = OpenOptions::new().create(true).append(true).open(&self.path).map_err(|e| {
      Error::new("E_AUDIT_IO", format!("open audit.log for append failed: {e}"))
    })?;
    writeln!(file, "{line}").map_err(|e| Error::new("E_AUDIT_IO", format!("write audit.log failed: {e}")))?;
    file.sync_all().map_err(|e| Error::new("E_AUDIT_IO", format!("sync audit.log failed: {e}")))?;
    if event.error_code.is_none() {
      self.seen_keys.insert(event.idempotency_key.clone());
    }
    self.events.push(event.clone());
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::{AuditLog, decode_audit_line, encode_audit_event};
  use entralith_vm::{effect::AuditEvent, value::Value};
  use std::collections::BTreeMap;

  fn sample_event(key: &str, effect: &str) -> AuditEvent {
    let mut ins = BTreeMap::new();
    ins.insert("dest".to_string(), Value::Str("VENDOR-123".to_string()));
    ins.insert("amount_minor".to_string(), Value::Int(50000));
    let mut outs = BTreeMap::new();
    outs.insert("STATUS".to_string(), Value::Str("COMPLETED".to_string()));
    AuditEvent::new("gpl-test", "step-1", 1, "system", 1_700_000_000, effect, key, ins, outs, None)
  }

  #[test]
  fn audit_roundtrip() {
    let ev = sample_event("PAY-001-XFER", "transfer");
    let line = encode_audit_event(&ev).expect("encode");
    let back = decode_audit_line(&line).expect("decode");
    assert_eq!(ev, back);
  }

  #[test]
  fn crash_recovery_no_double_transfer() {
    let dir = std::env::temp_dir().join(format!("entralith-persist-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("audit.log");
    let _ = std::fs::remove_file(&path);
    // Run 1: transfer, append, crash (drop log).
    {
      let mut log = AuditLog::open(&path).expect("open");
      assert!(!log.has_key("PAY-001-XFER"));
      log.append(&sample_event("PAY-001-XFER", "transfer")).expect("append");
      assert!(log.has_key("PAY-001-XFER"));
      assert_eq!(log.transfer_count(), 1);
    }
    // Crash recovery: reopen, same key must already be seen.
    {
      let log = AuditLog::open(&path).expect("reopen");
      assert!(log.has_key("PAY-001-XFER"));
      assert_eq!(log.transfer_count(), 1);
      assert_eq!(log.replay().len(), 1);
      // Second run must NOT transfer again: has_key is the guard.
      assert!(log.has_key("PAY-001-XFER"));
    }
    let _ = std::fs::remove_file(&path);
  }

  #[test]
  fn corrupt_line_fails_closed() {
    let dir = std::env::temp_dir().join(format!("entralith-persist-corrupt-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("audit.log");
    std::fs::write(&path, "this|is|not|valid\n").expect("write corrupt");
    assert!(AuditLog::open(&path).is_err());
    let _ = std::fs::remove_file(&path);
  }
}
'''
p2.write_text(persistence_rs)
print("host/persistence.rs: written")

# --- 3. host lib.rs export ---
p3 = repo / "crates/host/src/lib.rs"
t3 = p3.read_text()
if "pub mod persistence;" not in t3:
    t3 = t3.replace("pub mod approval;", "pub mod approval;\npub mod persistence;", 1)
    print("host lib.rs: added pub mod persistence")
else:
    print("host lib.rs: persistence already exported")
if "pub use persistence" not in t3:
    # Add re-export after gpl re-export
    old = "pub use gpl::{GplResult, run_gpl};"
    if old in t3:
        t3 = t3.replace(old, old + "\npub use persistence::AuditLog;", 1)
        print("host lib.rs: added AuditLog re-export")
    else:
        print("WARN: host lib.rs gpl re-export not found, skip AuditLog re-export")
else:
    print("host lib.rs: AuditLog already re-exported")
p3.write_text(t3)
print("DONE. Run: cargo test --workspace persistence")
