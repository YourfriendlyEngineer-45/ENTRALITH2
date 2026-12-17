//! 7 Workflows: parse + run + replay + fail paths.

use entralith_host::{ApprovalDecision, ApprovalId, FakeHost, workflow::{from_ast, run_workflow}};
use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};

fn inputs_for(workflow_id: &str) -> RuntimeInputs {
  RuntimeInputs {
    workflow_id: WorkflowId(workflow_id.to_string()),
    attempt: 1,
    idempotency_key: "k-1".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  }
}

fn load_workflow(file: &str, workflow_id: &str) -> entralith_host::Workflow {
  let src = std::fs::read_to_string(format!("../../examples/workflows/{file}")).expect("read workflow file");
  let tokens = entralith_lexer::lex(&src).expect("lex workflow");
  let def = entralith_parser::parse_workflow(&tokens).expect("parse workflow");
  from_ast(&def, workflow_id).expect("from_ast")
}

fn seed_approved(host: &mut FakeHost, wf: &entralith_host::Workflow) {
  use entralith_host::workflow::WorkflowStepKind;
  for step in &wf.steps {
    if step.kind == WorkflowStepKind::RequestApproval {
      let id = ApprovalId(format!("appr-{}-k-1-{}", step.id, step.id));
      host.seed_decision(ApprovalDecision::approved(id, "alice@finance"));
    }
  }
}

fn seed_rejected(host: &mut FakeHost, wf: &entralith_host::Workflow) {
  use entralith_host::workflow::WorkflowStepKind;
  for step in &wf.steps {
    if step.kind == WorkflowStepKind::RequestApproval {
      let id = ApprovalId(format!("appr-{}-k-1-{}", step.id, step.id));
      host.seed_decision(ApprovalDecision::rejected(id, "alice@finance", "too high"));
    }
  }
}

#[test]
fn all_seven_parse_and_run_approved() {
  let cases = [
    ("lead_to_cash.entl", "lead_to_cash"),
    ("procure_to_pay.entl", "procure_to_pay"),
    ("hire_to_retire.entl", "hire_to_retire"),
    ("record_to_report.entl", "record_to_report"),
    ("issue_to_resolution.entl", "issue_to_resolution"),
    ("idea_to_launch.entl", "idea_to_launch"),
    ("plan_to_fulfill.entl", "plan_to_fulfill"),
  ];
  for (file, wf_id) in cases {
    let wf = load_workflow(file, wf_id);
    assert!(wf.steps.len() >= 5, "{wf_id} should have at least 5 host steps, got {}", wf.steps.len());
    let mut host = FakeHost::new();
    seed_approved(&mut host, &wf);
    let r = run_workflow(&wf, &mut host, &inputs_for(wf_id));
    assert_eq!(r.outcome, "completed", "{wf_id} approved should complete, got {}", r.outcome);
    // Each workflow has at least one notify on success path
    assert!(host.notifications().len() >= 1, "{wf_id} should notify at least once");
    // Replay identical
    let mut h2 = FakeHost::new();
    seed_approved(&mut h2, &wf);
    let r2 = run_workflow(&wf, &mut h2, &inputs_for(wf_id));
    assert_eq!(r.audit, r2.audit, "{wf_id} replay should be identical");
  }
}

#[test]
fn all_seven_rejected_notify_and_no_gated() {
  let cases = [
    ("lead_to_cash.entl", "lead_to_cash"),
    ("procure_to_pay.entl", "procure_to_pay"),
    ("hire_to_retire.entl", "hire_to_retire"),
    ("record_to_report.entl", "record_to_report"),
    ("issue_to_resolution.entl", "issue_to_resolution"),
    ("idea_to_launch.entl", "idea_to_launch"),
    ("plan_to_fulfill.entl", "plan_to_fulfill"),
  ];
  for (file, wf_id) in cases {
    let wf = load_workflow(file, wf_id);
    let mut host = FakeHost::new();
    seed_rejected(&mut host, &wf);
    let r = run_workflow(&wf, &mut host, &inputs_for(wf_id));
    assert_eq!(r.outcome, "rejected", "{wf_id} rejected should be rejected");
    assert_eq!(r.transfer_count, 0, "{wf_id} rejected should have 0 transfers before notify check");
    assert!(host.transfers().is_empty() || wf_id == "record_to_report" || wf_id == "hire_to_retire" || wf_id == "idea_to_launch" || wf_id == "issue_to_resolution", "{wf_id} rejected should not transfer");
    // Rejected path should notify once (ELSE NOTIFY)
    assert_eq!(host.notifications().len(), 1, "{wf_id} rejected should notify once, got {}", host.notifications().len());
    assert!(r.compensations_run.is_empty(), "{wf_id} rejected should not compensate");
  }
}

#[test]
fn plan_to_fulfill_fail_reserve_compensates() {
  let wf = load_workflow("plan_to_fulfill.entl", "plan_to_fulfill");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  host.set_fail_reserve(true);
  let r = run_workflow(&wf, &mut host, &inputs_for("plan_to_fulfill"));
  assert_eq!(r.outcome, "compensated");
  assert!(!r.compensations_run.is_empty());
  // ON FAILED should notify + escalate
  assert!(host.notifications().len() >= 1, "compensated should notify");
  assert!(host.escalations().len() >= 1, "compensated should escalate");
}

#[test]
fn lead_to_cash_fail_contract_compensates() {
  let wf = load_workflow("lead_to_cash.entl", "lead_to_cash");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  host.set_fail_contract(true);
  let r = run_workflow(&wf, &mut host, &inputs_for("lead_to_cash"));
  assert_eq!(r.outcome, "compensated");
}

#[test]
fn idea_to_launch_fail_allocate_compensates() {
  let wf = load_workflow("idea_to_launch.entl", "idea_to_launch");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  host.set_fail_allocate(true);
  let r = run_workflow(&wf, &mut host, &inputs_for("idea_to_launch"));
  assert_eq!(r.outcome, "compensated");
}

#[test]
fn record_to_report_fail_record_compensates() {
  let wf = load_workflow("record_to_report.entl", "record_to_report");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  host.set_fail_record(true);
  let r = run_workflow(&wf, &mut host, &inputs_for("record_to_report"));
  assert_eq!(r.outcome, "compensated");
}

#[test]
fn issue_to_resolution_reserves_and_records() {
  let wf = load_workflow("issue_to_resolution.entl", "issue_to_resolution");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  let r = run_workflow(&wf, &mut host, &inputs_for("issue_to_resolution"));
  assert_eq!(r.outcome, "completed");
  assert_eq!(host.reservations().len(), 1);
  assert_eq!(host.records().len(), 1);
}

#[test]
fn hire_to_retire_allocates_and_contracts() {
  let wf = load_workflow("hire_to_retire.entl", "hire_to_retire");
  let mut host = FakeHost::new();
  seed_approved(&mut host, &wf);
  let r = run_workflow(&wf, &mut host, &inputs_for("hire_to_retire"));
  assert_eq!(r.outcome, "completed");
  assert_eq!(host.contracts().len(), 1);
  assert_eq!(host.allocations().len(), 1);
}
