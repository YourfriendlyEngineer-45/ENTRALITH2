//! GPL driver: Bytecode -> EffectVm -> FakeHost. Single path.
//! The DSL path (run_workflow) stays, but GPL programs never touch it.
//! GPL programs drive EffectVm directly and build the same AuditEvent shape.

use crate::{Host, ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest, AuditLog};
use entralith_vm::{effect::{EffectResponse, VmOutcome}, value::Value, vm::RuntimeInputs, EffectVm};
use entralith_vm::{effect::AuditEvent, opcode::Bytecode};
use std::collections::BTreeMap;

/// Result of running a GPL program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplResult {
  /// "completed" or "failed".
  pub outcome: String,
  /// Program return value, when completed.
  pub value: Option<Value>,
  /// Audit proof, one event per effect.
  pub audit: Vec<AuditEvent>,
  /// Transfers performed.
  pub transfer_count: usize,
  /// Error code when failed, else None.
  pub error_code: Option<String>,
}

fn get_str(inputs: &BTreeMap<String, Value>, key: &str, default: &str) -> String {
  match inputs.get(key) {
    Some(Value::Str(s)) => s.clone(),
    _ => default.to_string(),
  }
}

fn get_int(inputs: &BTreeMap<String, Value>, key: &str, default: i64) -> i64 {
  match inputs.get(key) {
    Some(Value::Int(i)) => *i,
    _ => default,
  }
}

fn parse_timeout_secs(inputs: &BTreeMap<String, Value>) -> u64 {
  // TIMEOUT = "48H" -> 172800. TIMEOUT_SECS int wins when present.
  if let Some(Value::Int(i)) = inputs.get("timeout_secs") {
    if *i >= 0 {
      return *i as u64;
    }
  }
  if let Some(Value::Int(i)) = inputs.get("timeout") {
    if *i >= 0 {
      return *i as u64;
    }
  }
  let raw = get_str(inputs, "timeout", "48H");
  if let Some(hours) = raw.strip_suffix('H') {
    if let Ok(h) = hours.parse::<u64>() {
      return h * 3600;
    }
  }
  172_800
}

fn amount_from(inputs: &BTreeMap<String, Value>) -> (i64, String) {
  if let Some(Value::Money(m)) = inputs.get("amount") {
    return (m.minor(), m.currency().to_string());
  }
  if let Some(Value::Int(i)) = inputs.get("amount_minor") {
    return (*i, get_str(inputs, "currency", "USD"));
  }
  if let Some(Value::Money(m)) = inputs.get("amount_minor") {
    let _ = m;
  }
  (get_int(inputs, "amount_minor", 0), get_str(inputs, "currency", "USD"))
}

fn kind_str(kind: ApprovalDecisionKind) -> &'static str {
  match kind {
    ApprovalDecisionKind::Approved => "APPROVED",
    ApprovalDecisionKind::Rejected => "REJECTED",
    ApprovalDecisionKind::Escalated => "ESCALATED",
    ApprovalDecisionKind::Expired => "EXPIRED",
  }
}

fn audit_for(
  workflow_id: &str,
  step_id: &str,
  effect: &str,
  inputs: &RuntimeInputs,
  key: &str,
  in_map: BTreeMap<String, Value>,
  out_map: BTreeMap<String, Value>,
  error_code: Option<String>,
) -> AuditEvent {
  AuditEvent::new(workflow_id.to_string(), step_id, 1, "system", inputs.clock_unix_seconds, effect, key, in_map, out_map, error_code)
}

/// Run GPL bytecode with FakeHost.
///
/// `mode` is the decision to seed for approvals the program creates:
/// "approved" (default), "rejected", "escalated", "expired", or any
/// "fail-*" mode (approved + that host failure flag).
/// Seeding happens right after request_approval, so the CLI never has
/// to guess the approval id ahead of time.
pub fn run_gpl(bytecode: &Bytecode, host: &mut impl Host, inputs: &RuntimeInputs, mode: &str) -> GplResult {
  // Fail flags from mode, same names as the CLI run-file modes.
  match mode {
    "fail-transfer" => host.set_fail_transfer(true),
    "fail-reserve" => host.set_fail_reserve(true),
    "fail-allocate" => host.set_fail_allocate(true),
    "fail-contract" => host.set_fail_contract(true),
    "fail-record" => host.set_fail_record(true),
    "fail-notify" => host.set_fail_notify(true),
    "fail-external" => host.set_fail_external(true),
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
        // Resolve the effect with FakeHost.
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
                // Seed the decision for the id we just created.
                let decision = match mode {
                  "rejected" => ApprovalDecision::rejected(id.clone(), "alice@finance", "amount too high"),
                  "escalated" => {
                    let mut d = ApprovalDecision::approved(id.clone(), "alice@finance");
                    d.kind = ApprovalDecisionKind::Escalated;
                    d
                  },
                  "expired" => {
                    let mut d = ApprovalDecision::approved(id.clone(), "alice@finance");
                    d.kind = ApprovalDecisionKind::Expired;
                    d
                  },
                  _ => ApprovalDecision::approved(id.clone(), "alice@finance"),
                };
                host.seed_decision(decision);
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
          "transfer" => match host.transfer(&key, in_map.clone()) {
            Ok(out) => {
              transfer_count += 1;
              Ok(out)
            },
            Err(e) => Err(e),
          },
          "notify" => host.notify(&key, in_map.clone()),
          "escalate" => host.escalate(&key, in_map.clone()),
          "reserve" => host.reserve(&key, in_map.clone()),
          "allocate" => host.allocate(&key, in_map.clone()),
          "contract" => host.create_contract(&key, in_map.clone()),
          "record" => host.record(&key, in_map.clone()),
          "call_external" => host.call_external(&key, in_map.clone()),
          "auth" => Ok(host.auth(&key, in_map.clone())),
          "rate_limit" => Ok(host.rate_limit(&key, in_map.clone())),
          "public_endpoint" => host.public_endpoint(&key, in_map.clone()),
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
            audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, outputs.clone(), None));
            outcome = vm.resume(EffectResponse::ok(outputs));
          },
          Err(e) => {
            let code = e.code().to_string();
            audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, BTreeMap::new(), Some(code.clone())));
            return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(code) };
          },
        }
      },
    }
  }
}

/// Decision for `mode` + `id`. Same seeding as `run_gpl`.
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
pub fn run_gpl_persistent(
  bytecode: &Bytecode,
  host: &mut impl Host,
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
    "fail-external" => host.set_fail_external(true),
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
          "call_external" => host.call_external(&key, in_map.clone()),
          "auth" => Ok(host.auth(&key, in_map.clone())),
          "rate_limit" => Ok(host.rate_limit(&key, in_map.clone())),
          "public_endpoint" => host.public_endpoint(&key, in_map.clone()),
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
            let event = audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map.clone(), outputs.clone(), None);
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
            let event = audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map.clone(), BTreeMap::new(), Some(code.clone()));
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

#[cfg(test)]
mod tests {
    use crate::FakeHost;
  use super::{run_gpl, run_gpl_persistent};
  use crate::{AuditLog};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  fn inputs() -> RuntimeInputs {
    RuntimeInputs { workflow_id: WorkflowId("gpl-test".to_string()), attempt: 1, idempotency_key: "k-demo".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 }
  }
  #[test]
  fn gpl_release_payment_approved_transfers() {
    let src = "DOMAIN FINANCE:\n  LET APPROVAL = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-001\")\n  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = \"48H\", IDEMPOTENCY_KEY = \"PAY-001-AWAIT\")\n  LET DECISION = DECISION_MAP.DECISION\n  IF DECISION == \"APPROVED\":\n    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = \"VENDOR-123\", IDEMPOTENCY_KEY = \"PAY-001-XFER\")\n    RETURN T.STATUS\n  ELSE:\n    RETURN \"REJECTED\"\n  END\n";
    let tokens = entralith_lexer::lex(src).expect("lex");
    let prog = entralith_parser::parse_gpl(&tokens).expect("parse");
    entralith_checker::check_gpl(&prog).expect("check");
    let bc = entralith_compiler::compile_gpl(&prog).expect("compile");
    let mut host = FakeHost::new();
    let result = run_gpl(&bc, &mut host, &inputs(), "approved");
    assert_eq!(result.outcome, "completed");
    assert_eq!(result.transfer_count, 1);
  }
  #[test]
  fn gpl_release_payment_rejected_no_transfer() {
    let src = "DOMAIN FINANCE:\n  LET APPROVAL = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-002\")\n  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = \"48H\", IDEMPOTENCY_KEY = \"PAY-002-AWAIT\")\n  LET DECISION = DECISION_MAP.DECISION\n  IF DECISION == \"APPROVED\":\n    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = \"VENDOR-123\", IDEMPOTENCY_KEY = \"PAY-002-XFER\")\n    RETURN T.STATUS\n  ELSE:\n    RETURN \"REJECTED\"\n  END\n";
    let tokens = entralith_lexer::lex(src).expect("lex");
    let prog = entralith_parser::parse_gpl(&tokens).expect("parse");
    entralith_checker::check_gpl(&prog).expect("check");
    let bc = entralith_compiler::compile_gpl(&prog).expect("compile");
    let mut host = FakeHost::new();
    let result = run_gpl(&bc, &mut host, &inputs(), "rejected");
    assert_eq!(result.outcome, "completed");
    assert_eq!(result.transfer_count, 0);
  }

  #[test]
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
    let first_value: Option<entralith_vm::value::Value>;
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
}
