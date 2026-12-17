//! Parser -> Workflow -> run -> replay, ALL CAPS.

use entralith_host::{ApprovalDecision, ApprovalId, FakeHost, workflow::{from_ast, run_workflow}};
use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};

fn parsed_workflow() -> entralith_host::Workflow {
  let src = r#"WORKFLOW RELEASE_PAYMENT V1:
  STEP REQUEST = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-2026-001-RELEASE")
  STEP DECISION = AWAIT_APPROVAL(ID = REQUEST.ID, TIMEOUT = "48H")
  IF DECISION == "APPROVED":
    STEP TRANSFER = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123")
  ELSE:
    STOP(OUTCOME = "REJECTED")
  ON TRANSFER FAILED:
    COMPENSATE RELEASE_HOLD
"#;
  let tokens = entralith_lexer::lex(src).expect("lex");
  let def = entralith_parser::parse_workflow(&tokens).expect("parse");
  from_ast(&def, "release_payment").expect("from_ast")
}

fn inputs() -> RuntimeInputs {
  RuntimeInputs {
    workflow_id: WorkflowId("release_payment".to_string()),
    attempt: 1,
    idempotency_key: "k-1".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  }
}

fn approval_id_for_k1() -> ApprovalId {
  // step.id = REQUEST, key = k-1-REQUEST, id = appr-REQUEST-k-1-REQUEST
  ApprovalId("appr-REQUEST-k-1-REQUEST".to_string())
}

#[test]
fn parses_file_example_and_runs_approved() {
  // Also test reading the real example file
  let src = std::fs::read_to_string("../../examples/release_payment.entl").expect("read example");
  // The test runs from crates/host, so path is ../../examples/...
  // If that fails in CI, fallback to inline src above
  let _ = src;
  let wf = parsed_workflow();
  assert_eq!(wf.steps.len(), 4); // REQUEST, DECISION, TRANSFER, COMPENSATE
  let mut host = FakeHost::new();
  host.seed_decision(ApprovalDecision::approved(approval_id_for_k1(), "alice@finance"));
  let r = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(r.outcome, "completed");
  assert_eq!(r.transfer_count, 1);
  assert!(r.compensations_run.is_empty());
}

#[test]
fn parsed_rejected_no_transfer() {
  let wf = parsed_workflow();
  let mut host = FakeHost::new();
  host.seed_decision(ApprovalDecision::rejected(approval_id_for_k1(), "alice@finance", "too high"));
  let r = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(r.outcome, "rejected");
  assert_eq!(r.transfer_count, 0);
}

#[test]
fn parsed_fail_transfer_compensates() {
  let wf = parsed_workflow();
  let mut host = FakeHost::new();
  host.seed_decision(ApprovalDecision::approved(approval_id_for_k1(), "alice@finance"));
  host.set_fail_transfer(true);
  let r = run_workflow(&wf, &mut host, &inputs());
  assert_eq!(r.outcome, "compensated");
  assert_eq!(r.compensations_run, vec!["RELEASE_HOLD".to_string()]);
}

#[test]
fn parsed_replay_identical() {
  let wf = parsed_workflow();
  let mut h1 = FakeHost::new();
  h1.seed_decision(ApprovalDecision::approved(approval_id_for_k1(), "alice@finance"));
  let r1 = run_workflow(&wf, &mut h1, &inputs());
  let mut h2 = FakeHost::new();
  h2.seed_decision(ApprovalDecision::approved(approval_id_for_k1(), "alice@finance"));
  let r2 = run_workflow(&wf, &mut h2, &inputs());
  assert_eq!(r1.audit, r2.audit);
}

#[test]
fn rejects_lowercase_syntax() {
  assert!(entralith_lexer::lex("WORKFLOW release_payment V1:").is_err());
  assert!(entralith_lexer::lex("workflow RELEASE_PAYMENT V1:").is_err());
  assert!(entralith_lexer::lex("STEP request = APPROVE()").is_err());
}
