//! Workflow orchestration for the DSL subset.
//! DSL workflows compile to a Workflow plan, not directly to bytecode.
//! GPL programs use EffectVm. Both share EffectRequest/Response and AuditEvent,
//! so replay is identical if host responses are identical.
//!
//! Organized by 7 Domains:
//! PEOPLE (APPROVE), FINANCE (TRANSFER, RECORD), OPERATIONS (STEP, IF, ON FAILED),
//! COMMERCIAL (CONTRACT), CUSTOMER (NOTIFY, CONTRACT), SUPPLY (RESERVE, ALLOCATE),
//! GOVERNANCE (ESCALATE, COMPENSATE, STOP).
//! Workflows: LEAD_TO_CASH, PROCURE_TO_PAY, HIRE_TO_RETIRE, RECORD_TO_REPORT,
//! ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, PLAN_TO_FULFILL.
//! See spec/domains/ and spec/workflows.md.

use crate::{Host, 
  approval::{ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest},
};
use entralith_vm::{effect::AuditEvent, value::Value, vm::RuntimeInputs};
use std::collections::BTreeMap;

/// Kind of a workflow step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowStepKind {
  /// RequestApproval variant.
  RequestApproval,
  /// AwaitApproval variant.
  AwaitApproval,
  /// Transfer variant.
  Transfer,
  /// Notify variant.
  Notify,
  /// Escalate variant.
  Escalate,
  /// Reserve variant.
  Reserve,
  /// Allocate variant.
  Allocate,
  /// Contract variant.
  Contract,
  /// Record variant.
  Record,
  /// Compensate variant.
  Compensate,
}

/// One step in a workflow plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowStep {
  /// Id field.
  pub id: String,
  /// Kind field.
  pub kind: WorkflowStepKind,
  /// Params field.
  pub params: BTreeMap<String, Value>,
  /// True if this step is inside ON <X> FAILED. Only runs on failure.
  pub is_on_failed: bool,
  /// True if this step is inside ELSE (rejection path). Only runs when decision != APPROVED.
  pub is_on_rejected: bool,
  /// True if this step is inside IF DECISION == "APPROVED". Only runs when approved.
  pub requires_approved: bool,
}

impl WorkflowStep {
  /// Create a step. Flags default to false.
  #[must_use]
  pub fn new(id: impl Into<String>, kind: WorkflowStepKind, params: BTreeMap<String, Value>) -> Self {
    Self { id: id.into(), kind, params, is_on_failed: false, is_on_rejected: false, requires_approved: false }
  }

  /// Create a step with flags.
  #[must_use]
  pub fn new_flagged(
    id: impl Into<String>,
    kind: WorkflowStepKind,
    params: BTreeMap<String, Value>,
    is_on_failed: bool,
    is_on_rejected: bool,
    requires_approved: bool,
  ) -> Self {
    Self { id: id.into(), kind, params, is_on_failed, is_on_rejected, requires_approved }
  }
}

/// A workflow plan. Serializable, printable, diffable, replayable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
  /// Version field.
  pub version: u32,
  /// Workflow id field.
  pub workflow_id: String,
  /// Steps field.
  pub steps: Vec<WorkflowStep>,
}

/// Result of running a workflow. Audit is the proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowResult {
  /// Outcome field.
  pub outcome: String,
  /// Audit field.
  pub audit: Vec<AuditEvent>,
  /// Compensations run field.
  pub compensations_run: Vec<String>,
  /// Transfer count field.
  pub transfer_count: usize,
}

fn get_str(params: &BTreeMap<String, Value>, key: &str, default: &str) -> String {
  match params.get(key) {
    Some(Value::Str(s)) => s.clone(),
    _ => default.to_string(),
  }
}

fn get_int(params: &BTreeMap<String, Value>, key: &str, default: i64) -> i64 {
  match params.get(key) {
    Some(Value::Int(i)) => *i,
    _ => default,
  }
}

fn audit_for(
  workflow: &Workflow,
  step_id: &str,
  effect: &str,
  actor: &str,
  inputs: &RuntimeInputs,
  key: &str,
  in_map: BTreeMap<String, Value>,
  out_map: BTreeMap<String, Value>,
  error_code: Option<String>,
) -> AuditEvent {
  AuditEvent::new(
    workflow.workflow_id.clone(),
    step_id,
    workflow.version,
    actor,
    inputs.clock_unix_seconds,
    effect,
    key,
    in_map,
    out_map,
    error_code,
  )
}

/// Build the canonical release_payment example workflow.
/// Steps: request -> await -> transfer -> compensate (on failure only).
#[must_use]
pub fn release_payment_workflow(workflow_id: &str) -> Workflow {
  let mut request_params = BTreeMap::new();
  request_params.insert("requires_role".to_string(), Value::Str("finance_approver".to_string()));
  request_params.insert("timeout_secs".to_string(), Value::Int(172_800));
  request_params.insert("amount_minor".to_string(), Value::Int(50_000));
  request_params.insert("currency".to_string(), Value::Str("USD".to_string()));
  request_params.insert("requested_by".to_string(), Value::Str("ops-bot".to_string()));

  let mut transfer_params = BTreeMap::new();
  transfer_params.insert("amount_minor".to_string(), Value::Int(50_000));
  transfer_params.insert("currency".to_string(), Value::Str("USD".to_string()));
  transfer_params.insert("destination".to_string(), Value::Str("vendor-123".to_string()));

  let mut compensate_params = BTreeMap::new();
  compensate_params.insert("name".to_string(), Value::Str("release_hold".to_string()));

  Workflow {
    version: 1,
    workflow_id: workflow_id.to_string(),
    steps: vec![
      WorkflowStep::new("request", WorkflowStepKind::RequestApproval, request_params),
      WorkflowStep::new("await", WorkflowStepKind::AwaitApproval, BTreeMap::new()),
      WorkflowStep::new_flagged("transfer", WorkflowStepKind::Transfer, transfer_params, false, false, true),
      WorkflowStep::new_flagged("compensate", WorkflowStepKind::Compensate, compensate_params, true, false, false),
    ],
  }
}

fn run_on_failed_steps(
  workflow: &Workflow,
  host: &mut impl Host,
  inputs: &RuntimeInputs,
  audit: &mut Vec<AuditEvent>,
  compensations_run: &mut Vec<String>,
) {
  for step in workflow.steps.iter().filter(|s| s.is_on_failed) {
    let key = format!("{}-{}-onfailed", inputs.idempotency_key, step.id);
    match step.kind {
      WorkflowStepKind::Compensate => {
        let comp_name = get_str(&step.params, "name", &step.id);
        let _ = host.compensate(&comp_name, &key);
        if !compensations_run.contains(&comp_name) {
          compensations_run.push(comp_name.clone());
        }
        let mut out_map = BTreeMap::new();
        out_map.insert("compensation".to_string(), Value::Str(comp_name.clone()));
        audit.push(audit_for(workflow, &step.id, "compensate", "system", inputs, &key, step.params.clone(), out_map, None));
      },
      WorkflowStepKind::Notify => {
        match host.notify(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "notify", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(workflow, &step.id, "notify", "system", inputs, &key, step.params.clone(), BTreeMap::new(), Some(e.code().to_string())));
          },
        }
      },
      WorkflowStepKind::Escalate => {
        match host.escalate(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "escalate", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(workflow, &step.id, "escalate", "system", inputs, &key, step.params.clone(), BTreeMap::new(), Some(e.code().to_string())));
          },
        }
      },
      _ => {
        // Other kinds in ON FAILED are ignored in v1, they are not compensations.
        continue;
      },
    }
  }
}

fn run_on_rejected_steps(
  workflow: &Workflow,
  host: &mut impl Host,
  inputs: &RuntimeInputs,
  audit: &mut Vec<AuditEvent>,
) {
  for step in workflow.steps.iter().filter(|s| s.is_on_rejected) {
    let key = format!("{}-{}-rejected", inputs.idempotency_key, step.id);
    match step.kind {
      WorkflowStepKind::Notify => {
        match host.notify(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "notify", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(workflow, &step.id, "notify", "system", inputs, &key, step.params.clone(), BTreeMap::new(), Some(e.code().to_string())));
          },
        }
      },
      WorkflowStepKind::Escalate => {
        match host.escalate(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "escalate", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(workflow, &step.id, "escalate", "system", inputs, &key, step.params.clone(), BTreeMap::new(), Some(e.code().to_string())));
          },
        }
      },
      _ => continue,
    }
  }
}

/// Run a workflow deterministically.
/// - If approval is rejected / escalated / expired: run on_rejected NOTIFY/ESCALATE, no transfer, no compensation.
/// - If any gated effect (transfer, reserve, allocate, contract, record) fails: run on_failed steps, return outcome "compensated".
/// - If all succeed: outcome "completed".
/// - Audit is built from RuntimeInputs.clock, never SystemTime, so replay is identical.
pub fn run_workflow(workflow: &Workflow, host: &mut impl Host, inputs: &RuntimeInputs) -> WorkflowResult {
  let mut audit: Vec<AuditEvent> = Vec::new();
  let mut compensations_run: Vec<String> = Vec::new();
  let mut transfer_count: usize = 0;
  let mut approval_id: Option<ApprovalId> = None;
  let mut decision: Option<ApprovalDecision> = None;

  for step in &workflow.steps {
    // Skip ON FAILED and ON REJECTED steps in main loop, they run on their paths.
    if step.is_on_failed || step.is_on_rejected {
      continue;
    }
    // Gated steps require approved decision. If decision is set and not approved, skip.
    if step.requires_approved {
      match &decision {
        Some(d) if d.kind == ApprovalDecisionKind::Approved => {},
        Some(_) => continue,
        None => continue,
      }
    }
    match step.kind {
      WorkflowStepKind::RequestApproval => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        let req = ApprovalRequest {
          step_id: step.id.clone(),
          requires_role: get_str(&step.params, "requires_role", "finance_approver"),
          timeout_secs: u64::try_from(get_int(&step.params, "timeout_secs", 172_800)).unwrap_or(172_800),
          idempotency_key: key.clone(),
          amount_minor: get_int(&step.params, "amount_minor", 0),
          currency: get_str(&step.params, "currency", "USD"),
          requested_by: get_str(&step.params, "requested_by", "ops-bot"),
        };
        let in_map = step.params.clone();
        match host.request_approval(req) {
          Ok(id) => {
            approval_id = Some(id.clone());
            let mut out_map = BTreeMap::new();
            out_map.insert("approval_id".to_string(), Value::Str(id.0.clone()));
            audit.push(audit_for(workflow, &step.id, "request_approval", "system", inputs, &key, in_map, out_map, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "request_approval",
              "system",
              inputs,
              &key,
              in_map,
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            return WorkflowResult { outcome: "failed".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::AwaitApproval => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        let id = match approval_id.clone() {
          Some(id) => id,
          None => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "await_approval",
              "system",
              inputs,
              &key,
              BTreeMap::new(),
              BTreeMap::new(),
              Some("E_NO_APPROVAL".to_string()),
            ));
            return WorkflowResult { outcome: "failed".to_string(), audit, compensations_run, transfer_count };
          },
        };
        match host.await_approval(&id) {
          Ok(d) => {
            let kind_str = match d.kind {
              ApprovalDecisionKind::Approved => "approved",
              ApprovalDecisionKind::Rejected => "rejected",
              ApprovalDecisionKind::Escalated => "escalated",
              ApprovalDecisionKind::Expired => "expired",
            };
            let mut out_map = BTreeMap::new();
            out_map.insert("decision".to_string(), Value::Str(kind_str.to_string()));
            out_map.insert("actor".to_string(), Value::Str(d.actor.clone()));
            audit.push(audit_for(workflow, &step.id, "await_approval", &d.actor, inputs, &key, BTreeMap::new(), out_map, None));
            let was_approved = d.kind == ApprovalDecisionKind::Approved;
            decision = Some(d.clone());
            if !was_approved {
              let outcome = match d.kind {
                ApprovalDecisionKind::Rejected => "rejected",
                ApprovalDecisionKind::Escalated => "escalated",
                ApprovalDecisionKind::Expired => "expired",
                ApprovalDecisionKind::Approved => "completed",
              };
              // Run ON REJECTED notify/escalate, then stop. No transfer, no compensation.
              run_on_rejected_steps(workflow, host, inputs, &mut audit);
              return WorkflowResult { outcome: outcome.to_string(), audit, compensations_run, transfer_count };
            }
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "await_approval",
              "system",
              inputs,
              &key,
              BTreeMap::new(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            return WorkflowResult { outcome: "failed".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Transfer => {
        let is_approved = match &decision {
          Some(d) => d.kind == ApprovalDecisionKind::Approved,
          None => false,
        };
        if !is_approved {
          continue;
        }
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.transfer(&key, step.params.clone()) {
          Ok(outputs) => {
            transfer_count += 1;
            audit.push(audit_for(workflow, &step.id, "transfer", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "transfer",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            run_on_failed_steps(workflow, host, inputs, &mut audit, &mut compensations_run);
            return WorkflowResult { outcome: "compensated".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Notify => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.notify(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "notify", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "notify",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            // Notify failure does not trigger compensation in v1, it is best-effort but audited.
          },
        }
      },
      WorkflowStepKind::Escalate => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.escalate(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "escalate", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "escalate",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
          },
        }
      },
      WorkflowStepKind::Reserve => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.reserve(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "reserve", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "reserve",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            run_on_failed_steps(workflow, host, inputs, &mut audit, &mut compensations_run);
            return WorkflowResult { outcome: "compensated".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Allocate => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.allocate(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "allocate", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "allocate",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            run_on_failed_steps(workflow, host, inputs, &mut audit, &mut compensations_run);
            return WorkflowResult { outcome: "compensated".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Contract => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.create_contract(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "contract", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "contract",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            run_on_failed_steps(workflow, host, inputs, &mut audit, &mut compensations_run);
            return WorkflowResult { outcome: "compensated".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Record => {
        let key = format!("{}-{}", inputs.idempotency_key, step.id);
        match host.record(&key, step.params.clone()) {
          Ok(outputs) => {
            audit.push(audit_for(workflow, &step.id, "record", "system", inputs, &key, step.params.clone(), outputs, None));
          },
          Err(e) => {
            audit.push(audit_for(
              workflow,
              &step.id,
              "record",
              "system",
              inputs,
              &key,
              step.params.clone(),
              BTreeMap::new(),
              Some(e.code().to_string()),
            ));
            run_on_failed_steps(workflow, host, inputs, &mut audit, &mut compensations_run);
            return WorkflowResult { outcome: "compensated".to_string(), audit, compensations_run, transfer_count };
          },
        }
      },
      WorkflowStepKind::Compensate => {
        continue;
      },
    }
  }

  WorkflowResult { outcome: "completed".to_string(), audit, compensations_run, transfer_count }
}


// --- Conversion from parsed ALL CAPS AST -> host Workflow ---

use entralith_ast::{ArgValue, WorkflowDef, WorkflowStepDef as AstStep};

fn param_to_value(p: &entralith_ast::Param) -> (String, Value) {
  let key = p.name.clone();
  let val = match &p.value {
    ArgValue::Str(s) => {
      if key == "TIMEOUT" {
        Value::Int(parse_duration_secs(s))
      } else {
        Value::Str(s.clone())
      }
    },
    ArgValue::Int(i) => Value::Int(*i),
    ArgValue::Decimal(d) => Value::Str(d.clone()),
    ArgValue::Ident(s) => Value::Str(s.clone()),
    ArgValue::Ref { step, field } => Value::Str(format!("{step}.{field}")),
    ArgValue::Amount { minor, currency } => {
      let _ = currency;
      Value::Int(*minor)
    },
  };
  (key, val)
}

fn convert_params(params: &[entralith_ast::Param]) -> BTreeMap<String, Value> {
  let mut map = BTreeMap::new();
  for p in params {
    if let ArgValue::Amount { minor, currency } = &p.value {
      map.insert("amount_minor".to_string(), Value::Int(*minor));
      map.insert("currency".to_string(), Value::Str(currency.clone()));
    } else {
      let (k, v) = param_to_value(p);
      if k == "TIMEOUT" {
        map.insert("timeout_secs".to_string(), v);
      } else if k == "ID" {
        map.insert("id_ref".to_string(), v);
      } else {
        map.insert(k.to_lowercase(), v);
      }
    }
  }
  map
}

fn parse_duration_secs(s: &str) -> i64 {
  let s = s.trim();
  if s.is_empty() { return 0; }
  let (num_part, unit) = s.split_at(s.len().saturating_sub(1));
  let num: i64 = num_part.parse().unwrap_or(0);
  match unit {
    "H" => num.saturating_mul(3600),
    "M" => num.saturating_mul(60),
    "S" => num,
    "D" => num.saturating_mul(86_400),
    _ => num,
  }
}

fn ast_step_to_host(step: &AstStep, requires_approved: bool, is_on_failed: bool, is_on_rejected: bool) -> Option<WorkflowStep> {
  match step {
    AstStep::Approve { id, params } => {
      let mut map = convert_params(params);
      if !map.contains_key("requires_role") {
        map.insert("requires_role".to_string(), Value::Str("FINANCE_APPROVER".to_string()));
      }
      if !map.contains_key("timeout_secs") {
        map.insert("timeout_secs".to_string(), Value::Int(172_800));
      }
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::RequestApproval, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::AwaitApproval { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::AwaitApproval, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Transfer { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Transfer, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Notify { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Notify, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Escalate { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Escalate, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Reserve { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Reserve, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Allocate { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Allocate, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Contract { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Contract, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Record { id, params } => {
      let map = convert_params(params);
      Some(WorkflowStep::new_flagged(id.clone(), WorkflowStepKind::Record, map, is_on_failed, is_on_rejected, requires_approved))
    },
    AstStep::Compensate { name } => {
      let mut map = BTreeMap::new();
      map.insert("name".to_string(), Value::Str(name.clone()));
      Some(WorkflowStep::new_flagged("compensate", WorkflowStepKind::Compensate, map, true, false, false))
    },
    AstStep::Stop { .. } => None,
    AstStep::If { .. } | AstStep::OnFailed { .. } => None,
  }
}

/// Convert a parsed ALL CAPS WorkflowDef into a runnable host Workflow.
///
/// # Errors
/// Returns `Error` with code `E_PARSE` if no APPROVE / AWAIT step found.
pub fn from_ast(def: &WorkflowDef, workflow_id: &str) -> Result<Workflow, entralith_vm::Error> {
  use entralith_vm::Error;
  let mut steps: Vec<WorkflowStep> = Vec::new();
  let mut found_approve = false;
  let mut found_await = false;
  for step in &def.steps {
    match step {
      AstStep::Approve { .. } | AstStep::AwaitApproval { .. } | AstStep::Transfer { .. } | AstStep::Notify { .. } | AstStep::Escalate { .. } | AstStep::Reserve { .. } | AstStep::Allocate { .. } | AstStep::Contract { .. } | AstStep::Record { .. } => {
        if let AstStep::Approve { .. } = step { found_approve = true; }
        if let AstStep::AwaitApproval { .. } = step { found_await = true; }
        if let Some(h) = ast_step_to_host(step, false, false, false) {
          steps.push(h);
        }
      },
      AstStep::If { condition: _, then_steps, else_steps } => {
        for ts in then_steps {
          if let Some(h) = ast_step_to_host(ts, true, false, false) {
            steps.push(h);
          } else if let AstStep::If { .. } = ts {
            // Nested IF not supported in v1, ignore.
          }
        }
        for es in else_steps {
          match es {
            AstStep::Stop { .. } => continue,
            AstStep::Compensate { .. } => {
              if let Some(h) = ast_step_to_host(es, false, true, false) {
                steps.push(h);
              }
            },
            _ => {
              if let Some(h) = ast_step_to_host(es, false, false, true) {
                steps.push(h);
              }
            },
          }
        }
      },
      AstStep::OnFailed { step_id: _, steps: comp_steps } => {
        for cs in comp_steps {
          if let Some(h) = ast_step_to_host(cs, false, true, false) {
            steps.push(h);
          }
        }
      },
      AstStep::Compensate { name } => {
        let mut map = BTreeMap::new();
        map.insert("name".to_string(), Value::Str(name.clone()));
        steps.push(WorkflowStep::new_flagged("compensate", WorkflowStepKind::Compensate, map, true, false, false));
      },
      AstStep::Stop { .. } => {
        continue;
      },
    }
  }
  if !found_approve {
    return Err(Error::new("E_PARSE", "WORKFLOW missing APPROVE step"));
  }
  if !found_await {
    return Err(Error::new("E_PARSE", "WORKFLOW missing AWAIT_APPROVAL step"));
  }
  Ok(Workflow { version: def.version, workflow_id: workflow_id.to_string(), steps })
}
