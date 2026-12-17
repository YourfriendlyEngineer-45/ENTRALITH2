//! Integration tests: approve + await_approval + compensation + replay.

use entralith_host::{
  ApprovalDecision, ApprovalId, FakeHost,
  workflow::{release_payment_workflow, run_workflow},
};
use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};

fn inputs() -> RuntimeInputs {
  RuntimeInputs {
    workflow_id: WorkflowId("w-1".to_string()),
    attempt: 1,
    idempotency_key: "k-1".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  }
}

fn approved_host() -> FakeHost {
  let mut host = FakeHost::new();
  let id = ApprovalId("appr-request-k-1-request".to_string());
  host.seed_decision(ApprovalDecision::approved(id, "alice@finance"));
  host
}

#[test]
fn approved_transfer_succeeds_no_compensation() {
  let wf = release_payment_workflow("w-1");
  let mut host = approved_host();
  let result = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(result.outcome, "completed");
  assert_eq!(result.transfer_count, 1);
  assert!(result.compensations_run.is_empty());
  assert_eq!(host.transfers().len(), 1);
  assert_eq!(result.audit.len(), 3);
}

#[test]
fn rejected_no_transfer_no_compensation() {
  let wf = release_payment_workflow("w-1");
  let mut host = FakeHost::new();
  let id = ApprovalId("appr-request-k-1-request".to_string());
  host.seed_decision(ApprovalDecision::rejected(id, "alice@finance", "amount too high"));
  let result = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(result.outcome, "rejected");
  assert_eq!(result.transfer_count, 0);
  assert!(result.compensations_run.is_empty());
  assert_eq!(host.transfers().len(), 0);
}

#[test]
fn approved_transfer_fails_then_compensates() {
  let wf = release_payment_workflow("w-1");
  let mut host = approved_host();
  host.set_fail_transfer(true);
  let result = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(result.outcome, "compensated");
  assert_eq!(result.transfer_count, 0);
  assert_eq!(result.compensations_run, vec!["release_hold".to_string()]);
  assert_eq!(host.compensations(), vec!["release_hold".to_string()]);
  assert_eq!(result.audit.len(), 4);
  assert_eq!(result.audit[2].error_code.as_deref(), Some("E_TRANSFER_FAILED"));
}

#[test]
fn replay_produces_identical_audit() {
  let wf = release_payment_workflow("w-1");
  let mut host1 = approved_host();
  let r1 = run_workflow(&wf, &mut host1, &inputs());
  let mut host2 = approved_host();
  let r2 = run_workflow(&wf, &mut host2, &inputs());
  assert_eq!(r1.audit, r2.audit);
  assert_eq!(r1.outcome, r2.outcome);
}

#[test]
fn replay_with_failed_transfer_is_identical() {
  let wf = release_payment_workflow("w-1");
  let mut h1 = approved_host();
  h1.set_fail_transfer(true);
  let r1 = run_workflow(&wf, &mut h1, &inputs());
  let mut h2 = approved_host();
  h2.set_fail_transfer(true);
  let r2 = run_workflow(&wf, &mut h2, &inputs());
  assert_eq!(r1.audit, r2.audit);
  assert_eq!(r1.outcome, "compensated");
}

#[test]
fn idempotent_request_approval_returns_same_id() {
  let mut host = FakeHost::new();
  let req1 = entralith_host::ApprovalRequest {
    step_id: "request".to_string(),
    requires_role: "finance_approver".to_string(),
    timeout_secs: 172_800,
    idempotency_key: "k-1-request".to_string(),
    amount_minor: 50_000,
    currency: "USD".to_string(),
    requested_by: "ops-bot".to_string(),
  };
  let req2 = req1.clone();
  let id1 = host.request_approval(req1).expect("first request");
  let id2 = host.request_approval(req2).expect("second request same key");
  assert_eq!(id1, id2);
}

#[test]
fn idempotent_transfer_does_not_double() {
  let mut host = FakeHost::new();
  let mut inputs_map = std::collections::BTreeMap::new();
  inputs_map.insert("amount_minor".to_string(), entralith_vm::value::Value::Int(50_000));
  let out1 = host.transfer("k-1-transfer", inputs_map.clone()).expect("first transfer");
  let out2 = host.transfer("k-1-transfer", inputs_map).expect("retry same key");
  assert_eq!(host.transfers().len(), 1);
  assert_eq!(out2.get("status"), Some(&entralith_vm::value::Value::Str("already_transferred".to_string())));
  assert_eq!(out1.get("status"), Some(&entralith_vm::value::Value::Str("transferred".to_string())));
}
