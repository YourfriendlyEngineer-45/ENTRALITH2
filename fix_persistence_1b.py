#!/usr/bin/env python3
"""fix_persistence_1b.py - Persistence 1b: wire AuditLog + has_key INSIDE run_gpl loop.
Run 1a first. Then: python3 fix_persistence_1b.py
Then: cargo test --workspace persistence
Adds AuditLog::cached_outputs + run_gpl_persistent + crash test.
"""
import pathlib, sys
repo = pathlib.Path.cwd()
if not (repo / "Cargo.toml").exists():
    print("ERROR: run from ~/entralith")
    sys.exit(1)
p_persist = repo / "crates/host/src/persistence.rs"
if not p_persist.exists():
    print("ERROR: run fix_persistence.py (1a) first, persistence.rs missing")
    sys.exit(1)

# --- 1. persistence.rs: cached_outputs ---
t = p_persist.read_text()
if "cached_outputs" not in t:
    old = "  /// True if `key` already completed successfully. Use before TRANSFER."
    new = """  /// Cached outputs for `key` if it already completed successfully.
  /// Use to replay without re-executing. None if not seen or failed.
  #[must_use]
  pub fn cached_outputs(&self, key: &str) -> Option<BTreeMap<String, Value>> {
    self.events.iter().find(|e| e.idempotency_key == key && e.error_code.is_none()).map(|e| e.outputs.clone())
  }

  /// True if `key` already completed successfully. Use before TRANSFER."""
    assert old in t, "persistence.rs has_key doc not found"
    t = t.replace(old, new, 1)
    print("persistence.rs: added cached_outputs")
else:
    print("persistence.rs: cached_outputs already present")
p_persist.write_text(t)

# --- 2. gpl.rs: import AuditLog + decision_for + run_gpl_persistent + tests ---
p_gpl = repo / "crates/host/src/gpl.rs"
g = p_gpl.read_text()
if "AuditLog" not in g:
    old_imp = "use crate::{ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest, FakeHost};"
    assert old_imp in g, "gpl.rs import not found"
    g = g.replace(old_imp, "use crate::{ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest, AuditLog, FakeHost};", 1)
    print("gpl.rs: added AuditLog import")
else:
    print("gpl.rs: AuditLog import already present")

if "run_gpl_persistent" not in g:
    # Add decision_for + run_gpl_persistent before #[cfg(test)]
    marker = "#[cfg(test)]"
    assert marker in g, "gpl.rs tests marker not found"
    new_fn = r'''/// Decision for `mode` + `id`. Same seeding as `run_gpl`.
#[must_use]
fn decision_for(mode: &str, id: ApprovalId) -> ApprovalDecision {
  match mode {
    "rejected" => ApprovalDecision::rejected(id, "alice@finance", "amount too high"),
    "escalated" => {
      let mut d = ApprovalDecision::approved(id, "alice@finance");
      d.kind = ApprovalDecisionKind::Escalated;
      d
    },
    "expired" => {
      let mut d = ApprovalDecision::approved(id, "alice@finance");
      d.kind = ApprovalDecisionKind::Expired;
      d
    },
    _ => ApprovalDecision::approved(id, "alice@finance"),
  }
}

/// Run GPL bytecode with persistent audit. Same as `run_gpl`, but:
/// - Before each effect, check `audit_log.has_key`. If seen, return cached
///   outputs without calling host again. No double transfer, no double notify.
/// - After each new effect, append to `audit_log` on disk + memory, fail-closed
///   if append fails. Crash after `Ok` never loses audit.
/// - On crash, reopen `AuditLog` and re-run same bytecode + inputs + mode.
///   Second run has `transfer_count == 0` and same result, audit still has 1 transfer.
#[allow(clippy::too_many_lines)]
pub fn run_gpl_persistent(
  bytecode: &Bytecode,
  host: &mut FakeHost,
  inputs: &RuntimeInputs,
  mode: &str,
  audit_log: &mut AuditLog,
) -> GplResult {
  match mode {
    "fail-transfer" => host.set_fail_transfer(true),
    "fail-reserve" => host.set_fail_reserve(true),
    "fail-allocate" => host.set_fail_allocate(true),
    "fail-contract" => host.set_fail_contract(true),
    "fail-record" => host.set_fail_record(true),
    "fail-notify" => host.set_fail_notify(true),
    _ => {},
  }
  let workflow_id = inputs.workflow_id.0.clone();
  let mut vm = EffectVm::new(bytecode.clone(), inputs.clone(), 100_000, 64);
  let mut audit = Vec::new();
  let mut transfer_count = 0usize;
  let mut outcome = vm.run_until_effect();
  loop {
    match outcome {
      VmOutcome::Completed(value) => {
        return GplResult { outcome: "completed".to_string(), value: Some(value), audit, transfer_count, error_code: None };
      },
      VmOutcome::Failed(err) => {
        return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(err.code().to_string()) };
      },
      VmOutcome::NeedEffect(req) => {
        let key = req.idempotency_key.clone();
        let in_map = req.inputs.clone();
        let step_id = req.step_id.clone();
        let effect = req.effect.clone();
        // 1. Cached? Return same outputs, no host call, no disk append.
        if let Some(cached) = audit_log.cached_outputs(&key) {
          if effect == "request_approval" {
            if let Some(Value::Str(id_s)) = cached.get("approval_id").or_else(|| cached.get("id")) {
              host.seed_decision(decision_for(mode, ApprovalId(id_s.clone())));
            }
          }
          audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, cached.clone(), None));
          outcome = vm.resume(EffectResponse::ok(cached));
          continue;
        }
        // 2. Not cached, resolve with FakeHost.
        let resolved: Result<BTreeMap<String, Value>, entralith_vm::Error> = match effect.as_str() {
          "request_approval" => {
            let (amount_minor, currency) = amount_from(&in_map);
            let approval_req = ApprovalRequest {
              step_id: step_id.clone(),
              requires_role: get_str(&in_map, "requires_role", "finance_approver"),
              timeout_secs: parse_timeout_secs(&in_map),
              idempotency_key: key.clone(),
              amount_minor,
              currency,
              requested_by: get_str(&in_map, "requested_by", "ops-bot"),
            };
            match host.request_approval(approval_req) {
              Ok(id) => {
                host.seed_decision(decision_for(mode, id.clone()));
                let mut out = BTreeMap::new();
                out.insert("approval_id".to_string(), Value::Str(id.0.clone()));
                out.insert("id".to_string(), Value::Str(id.0));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          "await_approval" => {
            let id_raw = get_str(&in_map, "id", "");
            let id = if id_raw.is_empty() { get_str(&in_map, "approval_id", "") } else { id_raw };
            match host.await_approval(&ApprovalId(id)) {
              Ok(d) => {
                let mut out = BTreeMap::new();
                out.insert("decision".to_string(), Value::Str(kind_str(d.kind).to_string()));
                out.insert("approver".to_string(), Value::Str(d.actor.clone()));
                out.insert("reason".to_string(), Value::Str(d.reason.clone()));
                out.insert("approval_id".to_string(), Value::Str(d.approval_id.0.clone()));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          "transfer" => host.transfer(&key, in_map.clone()),
          "notify" => host.notify(&key, in_map.clone()),
          "escalate" => host.escalate(&key, in_map.clone()),
          "reserve" => host.reserve(&key, in_map.clone()),
          "allocate" => host.allocate(&key, in_map.clone()),
          "contract" => host.create_contract(&key, in_map.clone()),
          "record" => host.record(&key, in_map.clone()),
          "compensate" => {
            let name = get_str(&in_map, "name", "release_hold");
            match host.compensate(&name, &key) {
              Ok(()) => {
                let mut out = BTreeMap::new();
                out.insert("compensation".to_string(), Value::Str(name));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          _ => Err(entralith_vm::Error::new("E_UNKNOWN_EFFECT", format!("unknown effect: {effect}"))),
        };
        match resolved {
          Ok(outputs) => {
            if effect == "transfer" {
              transfer_count += 1;
            }
            let event = audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, outputs.clone(), None);
            if let Err(e) = audit_log.append(&event) {
              let code = e.code().to_string();
              audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, BTreeMap::new(), Some(code.clone())));
              return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(code) };
            }
            audit.push(event);
            outcome = vm.resume(EffectResponse::ok(outputs));
          },
          Err(e) => {
            let code = e.code().to_string();
            let event = audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, BTreeMap::new(), Some(code.clone()));
            if let Err(append_err) = audit_log.append(&event) {
              let append_code = append_err.code().to_string();
              audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, BTreeMap::new(), Some(append_code.clone())));
              return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(append_code) };
            }
            audit.push(event);
            return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(code) };
          },
        }
      },
    }
  }
}

'''
    g = g.replace(marker, new_fn + marker, 1)
    print("gpl.rs: added run_gpl_persistent")
else:
    print("gpl.rs: run_gpl_persistent already present")

# --- 3. gpl.rs tests: update imports + add 1b test ---
if "run_gpl_persistent" not in g.split("#[cfg(test)]")[-1]:
    # Update test imports
    old_test_import = "  use super::run_gpl;\n  use crate::FakeHost;"
    if old_test_import in g:
        g = g.replace(old_test_import, "  use super::{run_gpl, run_gpl_persistent};\n  use crate::{AuditLog, FakeHost};", 1)
        print("gpl.rs tests: updated imports")
    else:
        print("WARN: gpl.rs test imports not found, check manually")
    # Add test before final } of file - append inside tests mod, before last }
    # Find last occurrence of "  }\n}\n" at end? Simpler: insert before final "}\n" of file
    test_code = r'''  #[test]
  fn gpl_persistent_crash_no_double_transfer() {
    let src = "DOMAIN FINANCE:\n  LET APPROVAL = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-001\")\n  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = \"48H\", IDEMPOTENCY_KEY = \"PAY-001-AWAIT\")\n  LET DECISION = DECISION_MAP.DECISION\n  IF DECISION == \"APPROVED\":\n    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = \"VENDOR-123\", IDEMPOTENCY_KEY = \"PAY-001-XFER\")\n    RETURN T.STATUS\n  ELSE:\n    RETURN \"REJECTED\"\n  END\n";
    let tokens = entralith_lexer::lex(src).expect("lex");
    let prog = entralith_parser::parse_gpl(&tokens).expect("parse");
    entralith_checker::check_gpl(&prog).expect("check");
    let bc = entralith_compiler::compile_gpl(&prog).expect("compile");
    let dir = std::env::temp_dir().join(format!("entralith-persist-1b-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("audit.log");
    let _ = std::fs::remove_file(&path);
    let mut first_value = None;
    // Run 1: transfer, append during run, crash (drop log + host).
    {
      let mut log = AuditLog::open(&path).expect("open 1");
      let mut host = FakeHost::new();
      let result = run_gpl_persistent(&bc, &mut host, &inputs(), "approved", &mut log);
      assert_eq!(result.outcome, "completed");
      assert_eq!(result.transfer_count, 1);
      assert_eq!(log.transfer_count(), 1);
      assert!(log.has_key("PAY-001-XFER"));
      assert_eq!(log.replay().len(), 3);
      first_value = result.value.clone();
    }
    // Run 2 after crash: fresh host, reopen log, same bytecode + inputs.
    {
      let mut log = AuditLog::open(&path).expect("reopen");
      assert!(log.has_key("PAY-001-XFER"));
      let mut host = FakeHost::new();
      let result = run_gpl_persistent(&bc, &mut host, &inputs(), "approved", &mut log);
      assert_eq!(result.outcome, "completed");
      assert_eq!(result.transfer_count, 0);
      assert_eq!(log.transfer_count(), 1);
      assert_eq!(log.replay().len(), 3);
      assert_eq!(result.value, first_value);
    }
    let _ = std::fs::remove_file(&path);
  }
'''
    # Insert before last closing brace of tests mod (file ends with "}\n")
    assert g.rstrip().endswith("}"), "gpl.rs should end with }"
    # Remove final } , insert test, re-add }
    stripped = g.rstrip()
    # stripped ends with "}\n}" (test mod + file?) Actually file ends with "  }\n}\n" -> tests fn close + mod close
    # We want to insert test_code before the final mod close: strip last "}\n", insert, then re-add
    if stripped.endswith("}"):
        stripped = stripped[:-1].rstrip()
        # Now stripped ends with "  }" (last test fn) - need to keep that, then insert test_code, then "}\n"
        g = stripped + "\n\n" + test_code + "}\n"
        print("gpl.rs tests: added 1b crash test")
    else:
        print("WARN: could not insert 1b test")
else:
    print("gpl.rs tests: 1b test already present")
p_gpl.write_text(g)

# --- 4. lib.rs export ---
p_lib = repo / "crates/host/src/lib.rs"
tlib = p_lib.read_text()
if "run_gpl_persistent" not in tlib:
    old = "pub use gpl::{GplResult, run_gpl};"
    if old in tlib:
        tlib = tlib.replace(old, "pub use gpl::{GplResult, run_gpl, run_gpl_persistent};", 1)
        print("lib.rs: exported run_gpl_persistent")
    else:
        # 1a may have changed line? Try alternative
        if "pub use gpl::{GplResult, run_gpl" in tlib:
            tlib = tlib.replace("pub use gpl::{GplResult, run_gpl", "pub use gpl::{GplResult, run_gpl, run_gpl_persistent", 1)
            print("lib.rs: exported run_gpl_persistent (alt)")
        else:
            print("WARN: lib.rs gpl export not found")
else:
    print("lib.rs: run_gpl_persistent already exported")
p_lib.write_text(tlib)
print("DONE. Run: cargo test --workspace persistence")
