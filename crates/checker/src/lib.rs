
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Types, names, effects, permissions. No execution.

use entralith_ast::{ArgValue, Param, Program, Stmt, WorkflowDef, WorkflowStepDef, GplExpr, GplProgram, GplStmt};
use std::{collections::BTreeSet, fmt};

/// Checker error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError {
  code: String,
  message: String,
}

impl CheckError {
  /// Create a new checker error.
  #[must_use]
  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
    Self { code: code.into(), message: message.into() }
  }
}

impl fmt::Display for CheckError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}: {}", self.code, self.message)
  }
}

impl std::error::Error for CheckError {}

/// Check a program.
///
/// # Errors
/// Returns `CheckError` on duplicate names or unsupported version.
pub fn check(program: &Program) -> Result<(), CheckError> {
  if program.version != 1 {
    return Err(CheckError::new("E_UNSUPPORTED_VERSION", "only version 1 is supported"));
  }
  let mut names = BTreeSet::new();
  for stmt in &program.statements {
    if let Stmt::Let { name, .. } = stmt {
      if !names.insert(name.clone()) {
        return Err(CheckError::new("E_DUPLICATE_NAME", format!("duplicate name: {name}")));
      }
    }
  }
  Ok(())
}

fn param_value<'a>(params: &'a [Param], name: &str) -> Option<&'a ArgValue> {
  params.iter().find(|p| p.name == name).map(|p| &p.value)
}

fn require_str_param(params: &[Param], name: &str, step_id: &str, kind: &str) -> Result<(), CheckError> {
  match param_value(params, name) {
    Some(ArgValue::Str(s)) if !s.trim().is_empty() => Ok(()),
    Some(ArgValue::Ident(s)) if !s.trim().is_empty() => Ok(()),
    _ => Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("{kind} step {step_id} missing {name}"))),
  }
}

fn require_idempotency(params: &[Param], step_id: &str, kind: &str) -> Result<(), CheckError> {
  match param_value(params, "IDEMPOTENCY_KEY") {
    Some(ArgValue::Str(s)) if !s.trim().is_empty() => Ok(()),
    _ => Err(CheckError::new("E_CHECK_MISSING_IDEMPOTENCY", format!("{kind} step {step_id} missing IDEMPOTENCY_KEY"))),
  }
}

fn check_amount_positive(params: &[Param], step_id: &str, kind: &str) -> Result<(), CheckError> {
  let Some(v) = param_value(params, "AMOUNT") else { return Ok(()); };
  let minor: i64 = match v {
    ArgValue::Amount { minor, .. } => *minor,
    ArgValue::Int(i) => {
      i.checked_mul(100).ok_or_else(|| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT overflow")))?
    },
    ArgValue::Decimal(d) => {
      let parts: Vec<&str> = d.split('.').collect();
      if parts.len() == 1 {
        let dollars: i64 = parts[0].parse().map_err(|_| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")))?;
        dollars.checked_mul(100).ok_or_else(|| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT overflow")))?
      } else if parts.len() == 2 {
        let dollars: i64 = parts[0].parse().map_err(|_| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")))?;
        let cents_str = parts[1];
        let cents: i64 = match cents_str.len() {
          0 => 0,
          1 => cents_str.parse::<i64>().map_err(|_| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")))?.checked_mul(10).ok_or_else(|| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT overflow")))?,
          2 => cents_str.parse().map_err(|_| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")))?,
          _ => cents_str[..2].parse().map_err(|_| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")))?,
        };
        dollars.checked_mul(100).and_then(|b| b.checked_add(cents)).ok_or_else(|| CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT overflow")))?
      } else {
        return Err(CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} bad AMOUNT {d}")));
      }
    },
    _ => return Err(CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT must be Amount / Int / Decimal"))),
  };
  if minor <= 0 {
    return Err(CheckError::new("E_CHECK_BAD_AMOUNT", format!("{kind} step {step_id} AMOUNT must be > 0")));
  }
  Ok(())
}

fn collect_step_ids(steps: &[WorkflowStepDef], ids: &mut BTreeSet<String>) -> Result<(), CheckError> {
  for step in steps {
    match step {
      WorkflowStepDef::Approve { id, .. }
      | WorkflowStepDef::AwaitApproval { id, .. }
      | WorkflowStepDef::Transfer { id, .. }
      | WorkflowStepDef::Notify { id, .. }
      | WorkflowStepDef::Escalate { id, .. }
      | WorkflowStepDef::Reserve { id, .. }
      | WorkflowStepDef::Allocate { id, .. }
      | WorkflowStepDef::Contract { id, .. }
      | WorkflowStepDef::Record { id, .. } => {
        if !ids.insert(id.clone()) {
          return Err(CheckError::new("E_CHECK_DUPLICATE_STEP", format!("duplicate step id: {id}")));
        }
      },
      WorkflowStepDef::If { then_steps, else_steps, .. } => {
        collect_step_ids(then_steps, ids)?;
        collect_step_ids(else_steps, ids)?;
      },
      WorkflowStepDef::OnFailed { steps: comp_steps, .. } => {
        collect_step_ids(comp_steps, ids)?;
      },
      WorkflowStepDef::Stop { .. } | WorkflowStepDef::Compensate { .. } => {},
    }
  }
  Ok(())
}

fn collect_on_failed(steps: &[WorkflowStepDef], out: &mut BTreeSet<String>) {
  for step in steps {
    match step {
      WorkflowStepDef::OnFailed { step_id, steps: comp_steps } => {
        out.insert(step_id.clone());
        collect_on_failed(comp_steps, out);
      },
      WorkflowStepDef::If { then_steps, else_steps, .. } => {
        collect_on_failed(then_steps, out);
        collect_on_failed(else_steps, out);
      },
      _ => {},
    }
  }
}

fn collect_transfer_ids(steps: &[WorkflowStepDef], out: &mut BTreeSet<String>) {
  for step in steps {
    match step {
      WorkflowStepDef::Transfer { id, .. } => {
        out.insert(id.clone());
      },
      WorkflowStepDef::If { then_steps, else_steps, .. } => {
        collect_transfer_ids(then_steps, out);
        collect_transfer_ids(else_steps, out);
      },
      WorkflowStepDef::OnFailed { steps: comp_steps, .. } => {
        collect_transfer_ids(comp_steps, out);
      },
      _ => {},
    }
  }
}

fn collect_idempotency_keys(steps: &[WorkflowStepDef], keys: &mut BTreeSet<String>) -> Result<(), CheckError> {
  for step in steps {
    match step {
      WorkflowStepDef::Approve { id, params }
      | WorkflowStepDef::Transfer { id, params }
      | WorkflowStepDef::Notify { id, params }
      | WorkflowStepDef::Escalate { id, params }
      | WorkflowStepDef::Reserve { id, params }
      | WorkflowStepDef::Allocate { id, params }
      | WorkflowStepDef::Contract { id, params }
      | WorkflowStepDef::Record { id, params } => {
        if let Some(ArgValue::Str(k)) = param_value(params, "IDEMPOTENCY_KEY") {
          if !keys.insert(k.clone()) {
            return Err(CheckError::new("E_CHECK_DUPLICATE_IDEMPOTENCY", format!("duplicate IDEMPOTENCY_KEY {k} in step {id}")));
          }
        }
      },
      WorkflowStepDef::If { then_steps, else_steps, .. } => {
        collect_idempotency_keys(then_steps, keys)?;
        collect_idempotency_keys(else_steps, keys)?;
      },
      WorkflowStepDef::OnFailed { steps: comp_steps, .. } => {
        collect_idempotency_keys(comp_steps, keys)?;
      },
      _ => {},
    }
  }
  Ok(())
}

fn has_kind(steps: &[WorkflowStepDef], is_approve: bool) -> bool {
  for step in steps {
    match step {
      WorkflowStepDef::Approve { .. } if is_approve => return true,
      WorkflowStepDef::AwaitApproval { .. } if !is_approve => return true,
      WorkflowStepDef::If { then_steps, else_steps, .. } => {
        if has_kind(then_steps, is_approve) || has_kind(else_steps, is_approve) {
          return true;
        }
      },
      WorkflowStepDef::OnFailed { steps: comp_steps, .. } => {
        if has_kind(comp_steps, is_approve) {
          return true;
        }
      },
      _ => {},
    }
  }
  false
}

fn check_steps(steps: &[WorkflowStepDef], all_ids: &BTreeSet<String>) -> Result<(), CheckError> {
  for step in steps {
    match step {
      WorkflowStepDef::Approve { id, params } => {
        require_str_param(params, "REQUIRES_ROLE", id, "APPROVE")?;
        require_str_param(params, "TIMEOUT", id, "APPROVE")?;
        require_idempotency(params, id, "APPROVE")?;
        check_amount_positive(params, id, "APPROVE")?;
      },
      WorkflowStepDef::AwaitApproval { id, params } => {
        require_str_param(params, "TIMEOUT", id, "AWAIT_APPROVAL")?;
        match param_value(params, "ID") {
          Some(ArgValue::Ref { step, .. }) => {
            if !all_ids.contains(step) {
              return Err(CheckError::new("E_CHECK_UNKNOWN_STEP", format!("AWAIT_APPROVAL step {id} refers to unknown step {step}")));
            }
          },
          _ => return Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("AWAIT_APPROVAL step {id} missing ID = <STEP>.ID"))),
        }
      },
      WorkflowStepDef::Transfer { id, params } => {
        if param_value(params, "AMOUNT").is_none() {
          return Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("TRANSFER step {id} missing AMOUNT")));
        }
        check_amount_positive(params, id, "TRANSFER")?;
        require_str_param(params, "DESTINATION", id, "TRANSFER")?;
        require_idempotency(params, id, "TRANSFER")?;
      },
      WorkflowStepDef::Notify { id, params } => {
        require_str_param(params, "TO", id, "NOTIFY")?;
        require_str_param(params, "CHANNEL", id, "NOTIFY")?;
        require_str_param(params, "MESSAGE", id, "NOTIFY")?;
        require_idempotency(params, id, "NOTIFY")?;
      },
      WorkflowStepDef::Escalate { id, params } => {
        require_str_param(params, "TO", id, "ESCALATE")?;
        require_str_param(params, "REASON", id, "ESCALATE")?;
        require_idempotency(params, id, "ESCALATE")?;
      },
      WorkflowStepDef::Reserve { id, params } => {
        require_str_param(params, "ITEM", id, "RESERVE")?;
        require_str_param(params, "WAREHOUSE", id, "RESERVE")?;
        match param_value(params, "QUANTITY") {
          Some(ArgValue::Int(q)) if *q > 0 => {},
          _ => return Err(CheckError::new("E_CHECK_BAD_QUANTITY", format!("RESERVE step {id} QUANTITY must be Int > 0"))),
        }
        require_idempotency(params, id, "RESERVE")?;
      },
      WorkflowStepDef::Allocate { id, params } => {
        require_str_param(params, "BUDGET", id, "ALLOCATE")?;
        require_str_param(params, "PROJECT", id, "ALLOCATE")?;
        if param_value(params, "AMOUNT").is_none() {
          return Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("ALLOCATE step {id} missing AMOUNT")));
        }
        check_amount_positive(params, id, "ALLOCATE")?;
        require_idempotency(params, id, "ALLOCATE")?;
      },
      WorkflowStepDef::Contract { id, params } => {
        if param_value(params, "CUSTOMER").is_none() && param_value(params, "EMPLOYEE").is_none() {
          return Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("CONTRACT step {id} missing CUSTOMER or EMPLOYEE")));
        }
        require_str_param(params, "TERMS", id, "CONTRACT")?;
        if param_value(params, "AMOUNT").is_none() {
          return Err(CheckError::new("E_CHECK_MISSING_PARAM", format!("CONTRACT step {id} missing AMOUNT")));
        }
        check_amount_positive(params, id, "CONTRACT")?;
        require_idempotency(params, id, "CONTRACT")?;
      },
      WorkflowStepDef::Record { id, params } => {
        require_str_param(params, "LEDGER", id, "RECORD")?;
        require_str_param(params, "PERIOD", id, "RECORD")?;
        check_amount_positive(params, id, "RECORD")?;
        require_idempotency(params, id, "RECORD")?;
      },
      WorkflowStepDef::Stop { params } => {
        require_str_param(params, "OUTCOME", "STOP", "STOP")?;
      },
      WorkflowStepDef::Compensate { name } => {
        if name.trim().is_empty() {
          return Err(CheckError::new("E_CHECK_MISSING_PARAM", "COMPENSATE missing name"));
        }
      },
      WorkflowStepDef::If { condition, then_steps, else_steps } => {
        if !all_ids.contains(&condition.left) {
          return Err(CheckError::new("E_CHECK_UNKNOWN_STEP", format!("IF condition refers to unknown step {}", condition.left)));
        }
        check_steps(then_steps, all_ids)?;
        check_steps(else_steps, all_ids)?;
      },
      WorkflowStepDef::OnFailed { step_id, steps: comp_steps } => {
        if !all_ids.contains(step_id) {
          return Err(CheckError::new("E_CHECK_UNKNOWN_STEP", format!("ON {step_id} FAILED refers to unknown step {step_id}")));
        }
        let has_comp = comp_steps.iter().any(|s| matches!(s, WorkflowStepDef::Compensate { .. }));
        if !has_comp {
          return Err(CheckError::new("E_CHECK_MISSING_COMPENSATE", format!("ON {step_id} FAILED has no COMPENSATE")));
        }
        check_steps(comp_steps, all_ids)?;
      },
    }
  }
  Ok(())
}

/// Check a WORKFLOW definition.
///
/// # Errors
/// Returns `CheckError` on duplicate step id, missing IDEMPOTENCY_KEY,
/// bad AMOUNT, missing TIMEOUT, missing ON FAILED for TRANSFER,
/// unknown step reference, or duplicate IDEMPOTENCY_KEY.
pub fn check_workflow(def: &WorkflowDef) -> Result<(), CheckError> {
  if def.version != 1 {
    return Err(CheckError::new("E_UNSUPPORTED_VERSION", "only version 1 is supported"));
  }
  if def.name.trim().is_empty() {
    return Err(CheckError::new("E_CHECK_MISSING_PARAM", "WORKFLOW missing name"));
  }
  if def.steps.is_empty() {
    return Err(CheckError::new("E_CHECK_MISSING_PARAM", "WORKFLOW has no steps"));
  }
  if !has_kind(&def.steps, true) {
    return Err(CheckError::new("E_CHECK_MISSING_PARAM", "WORKFLOW missing APPROVE step"));
  }
  if !has_kind(&def.steps, false) {
    return Err(CheckError::new("E_CHECK_MISSING_PARAM", "WORKFLOW missing AWAIT_APPROVAL step"));
  }
  let mut ids = BTreeSet::new();
  collect_step_ids(&def.steps, &mut ids)?;
  let mut on_failed = BTreeSet::new();
  collect_on_failed(&def.steps, &mut on_failed);
  let mut transfers = BTreeSet::new();
  collect_transfer_ids(&def.steps, &mut transfers);
  for tid in &transfers {
    if !on_failed.contains(tid) {
      return Err(CheckError::new("E_CHECK_MISSING_ON_FAILED", format!("TRANSFER step {tid} has no ON {tid} FAILED")));
    }
  }
  for oid in &on_failed {
    if !ids.contains(oid) {
      return Err(CheckError::new("E_CHECK_UNKNOWN_STEP", format!("ON {oid} FAILED refers to unknown step {oid}")));
    }
  }
  let mut keys = BTreeSet::new();
  collect_idempotency_keys(&def.steps, &mut keys)?;
  check_steps(&def.steps, &ids)?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::{check, check_workflow};
  use entralith_ast::{ArgValue, Expr, Literal, Param, Program, Stmt, WorkflowDef, WorkflowStepDef};
  #[test]
  fn rejects_duplicate_let() {
    let mut p = Program::new(1);
    p.statements.push(Stmt::Let { name: "x".to_string(), value: Expr::Literal(Literal::Int(1)) });
    p.statements.push(Stmt::Let { name: "x".to_string(), value: Expr::Literal(Literal::Int(2)) });
    assert!(check(&p).is_err());
  }
  fn param(name: &str, v: ArgValue) -> Param {
    Param { name: name.to_string(), value: v }
  }
  fn str_p(name: &str, s: &str) -> Param {
    param(name, ArgValue::Str(s.to_string()))
  }
  fn amt(minor: i64) -> Param {
    param("AMOUNT", ArgValue::Amount { minor, currency: "USD".to_string() })
  }
  fn good_workflow() -> WorkflowDef {
    WorkflowDef {
      name: "RELEASE_PAYMENT".to_string(),
      version: 1,
      steps: vec![
        WorkflowStepDef::Approve {
          id: "REQUEST".to_string(),
          params: vec![str_p("REQUIRES_ROLE", "FINANCE_APPROVER"), str_p("TIMEOUT", "48H"), amt(50000), str_p("IDEMPOTENCY_KEY", "K-1")],
        },
        WorkflowStepDef::AwaitApproval {
          id: "DECISION".to_string(),
          params: vec![param("ID", ArgValue::Ref { step: "REQUEST".to_string(), field: "ID".to_string() }), str_p("TIMEOUT", "48H")],
        },
        WorkflowStepDef::If {
          condition: entralith_ast::Condition { left: "DECISION".to_string(), right: "APPROVED".to_string() },
          then_steps: vec![WorkflowStepDef::Transfer {
            id: "TRANSFER".to_string(),
            params: vec![amt(50000), str_p("DESTINATION", "VENDOR-123"), str_p("IDEMPOTENCY_KEY", "K-2")],
          }],
          else_steps: vec![WorkflowStepDef::Stop { params: vec![str_p("OUTCOME", "REJECTED")] }],
        },
        WorkflowStepDef::OnFailed {
          step_id: "TRANSFER".to_string(),
          steps: vec![WorkflowStepDef::Compensate { name: "RELEASE_HOLD".to_string() }],
        },
      ],
    }
  }
  #[test]
  fn accepts_good_workflow() {
    assert!(check_workflow(&good_workflow()).is_ok());
  }
  #[test]
  fn rejects_duplicate_step_id() {
    let mut w = good_workflow();
    w.steps.push(WorkflowStepDef::Transfer {
      id: "TRANSFER".to_string(),
      params: vec![amt(100), str_p("DESTINATION", "X"), str_p("IDEMPOTENCY_KEY", "K-9")],
    });
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_missing_idempotency() {
    let mut w = good_workflow();
    if let WorkflowStepDef::Approve { params, .. } = &mut w.steps[0] {
      params.retain(|p| p.name != "IDEMPOTENCY_KEY");
    }
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_zero_amount() {
    let mut w = good_workflow();
    if let WorkflowStepDef::If { then_steps, .. } = &mut w.steps[2] {
      if let WorkflowStepDef::Transfer { params, .. } = &mut then_steps[0] {
        for p in params.iter_mut() {
          if p.name == "AMOUNT" {
            p.value = ArgValue::Amount { minor: 0, currency: "USD".to_string() };
          }
        }
      }
    }
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_missing_timeout() {
    let mut w = good_workflow();
    if let WorkflowStepDef::Approve { params, .. } = &mut w.steps[0] {
      params.retain(|p| p.name != "TIMEOUT");
    }
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_transfer_without_on_failed() {
    let mut w = good_workflow();
    w.steps.retain(|s| !matches!(s, WorkflowStepDef::OnFailed { .. }));
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_unknown_ref() {
    let mut w = good_workflow();
    if let WorkflowStepDef::AwaitApproval { params, .. } = &mut w.steps[1] {
      for p in params.iter_mut() {
        if p.name == "ID" {
          p.value = ArgValue::Ref { step: "NOPE".to_string(), field: "ID".to_string() };
        }
      }
    }
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_unknown_on_failed() {
    let mut w = good_workflow();
    if let WorkflowStepDef::OnFailed { step_id, .. } = &mut w.steps[3] {
      *step_id = "NOPE".to_string();
    }
    assert!(check_workflow(&w).is_err());
  }
  #[test]
  fn rejects_duplicate_idempotency() {
    let mut w = good_workflow();
    if let WorkflowStepDef::If { then_steps, .. } = &mut w.steps[2] {
      if let WorkflowStepDef::Transfer { params, .. } = &mut then_steps[0] {
        for p in params.iter_mut() {
          if p.name == "IDEMPOTENCY_KEY" {
            p.value = ArgValue::Str("K-1".to_string());
          }
        }
      }
    }
    assert!(check_workflow(&w).is_err());
  }
}

// --- GPL CHECKER ---

/// Known effect names in GPL.
fn gpl_effect_names() -> [&'static str; 14] {
  ["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE", "CALL_EXTERNAL", "AUTH", "RATE_LIMIT", "PUBLIC_ENDPOINT"]
}

/// Check one GPL expression against defined vars and known functions.
fn check_gpl_expr(
  expr: &GplExpr,
  defined: &BTreeSet<String>,
  funcs: &std::collections::BTreeMap<String, usize>,
) -> Result<(), CheckError> {
  match expr {
    GplExpr::Literal(_) | GplExpr::Money { .. } => Ok(()),
    GplExpr::Ident(name) => {
      if defined.contains(name) {
        Ok(())
      } else {
        Err(CheckError::new("E_UNDEFINED_VAR", format!("undefined variable: {name}")))
      }
    },
    GplExpr::Field { base, .. } => check_gpl_expr(base, defined, funcs),
    GplExpr::BinOp { left, right, .. } => {
      check_gpl_expr(left, defined, funcs)?;
      check_gpl_expr(right, defined, funcs)
    },
    GplExpr::Not(inner) => check_gpl_expr(inner, defined, funcs),
    GplExpr::Call { name, args } => {
      let arity = funcs.get(name).copied().ok_or_else(|| CheckError::new("E_UNKNOWN_FUNCTION", format!("unknown function: {name}")))?;
      if args.len() != arity {
        return Err(CheckError::new("E_ARITY", format!("function {name} takes {arity} args, got {}", args.len())));
      }
      for arg in args {
        check_gpl_expr(arg, defined, funcs)?;
      }
      Ok(())
    },
    GplExpr::Effect { name, params } => {
      if !gpl_effect_names().contains(&name.as_str()) {
        return Err(CheckError::new("E_UNKNOWN_EFFECT", format!("unknown effect: {name}")));
      }
      let mut seen: BTreeSet<String> = BTreeSet::new();
      for param in params {
        if !seen.insert(param.name.clone()) {
          return Err(CheckError::new("E_DUPLICATE_PARAM", format!("duplicate param: {}", param.name)));
        }
        check_gpl_expr(&param.value, defined, funcs)?;
      }
      // DNA: every effect except AWAIT carries its own idempotency key.
      if name.as_str() != "AWAIT_APPROVAL" && !seen.contains("IDEMPOTENCY_KEY") {
        return Err(CheckError::new("E_MISSING_IDEMPOTENCY_KEY", format!("effect {name} must carry IDEMPOTENCY_KEY")));
      }
      if name.as_str() == "CALL_EXTERNAL" && (!seen.contains("URL") || !seen.contains("METHOD") || !seen.contains("TIMEOUT")) {
        return Err(CheckError::new("E_MISSING_CALL_EXTERNAL_PARAM", "CALL_EXTERNAL must carry URL, METHOD and TIMEOUT"));
      }
      if name.as_str() == "AUTH" && !seen.contains("TOKEN") {
        return Err(CheckError::new("E_MISSING_AUTH_PARAM", "AUTH must carry TOKEN"));
      }
      if name.as_str() == "RATE_LIMIT" && (!seen.contains("KEY") || !seen.contains("LIMIT")) {
        return Err(CheckError::new("E_MISSING_RATE_LIMIT_PARAM", "RATE_LIMIT must carry KEY and LIMIT"));
      }
      if name.as_str() == "PUBLIC_ENDPOINT" && (!seen.contains("PATH") || !seen.contains("METHOD")) {
        return Err(CheckError::new("E_MISSING_ENDPOINT_PARAM", "PUBLIC_ENDPOINT must carry PATH and METHOD"));
      }
      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {
        return Err(CheckError::new("E_MISSING_APPROVE_PARAM", "APPROVE must carry REQUIRES_ROLE and TIMEOUT"));
      }
      Ok(())
    },
  }
}

/// Check one GPL block. `defined` is the vars visible on entry. Lets inside
/// the block do not leak out (a fresh set is used for the block).
fn check_gpl_block(
  stmts: &[GplStmt],
  defined_in: &BTreeSet<String>,
  funcs: &std::collections::BTreeMap<String, usize>,
  loop_depth: usize,
) -> Result<(), CheckError> {
  let mut defined = defined_in.clone();
  for stmt in stmts {
    match stmt {
      GplStmt::Let { name, value } => {
        check_gpl_expr(value, &defined, funcs)?;
        if defined.contains(name) {
          return Err(CheckError::new("E_DUPLICATE_NAME", format!("duplicate name: {name}")));
        }
        defined.insert(name.clone());
      },
      GplStmt::Assign { name, value } => {
        if !defined.contains(name) {
          return Err(CheckError::new("E_UNDEFINED_VAR", format!("assign to undefined variable: {name}")));
        }
        check_gpl_expr(value, &defined, funcs)?;
      },
      GplStmt::Expr(expr) => {
        check_gpl_expr(expr, &defined, funcs)?;
      },
      GplStmt::If { cond, then_body, else_body } => {
        check_gpl_expr(cond, &defined, funcs)?;
        check_gpl_block(then_body, &defined, funcs, loop_depth)?;
        check_gpl_block(else_body, &defined, funcs, loop_depth)?;
      },
      GplStmt::Loop { cond, body } => {
        check_gpl_expr(cond, &defined, funcs)?;
        check_gpl_block(body, &defined, funcs, loop_depth + 1)?;
      },
      GplStmt::Break => {
        if loop_depth == 0 {
          return Err(CheckError::new("E_BREAK_OUTSIDE_LOOP", "BREAK outside LOOP"));
        }
      },
      GplStmt::Return(expr) => {
        check_gpl_expr(expr, &defined, funcs)?;
      },
    }
  }
  Ok(())
}

/// Check a GPL program.
///
/// # Errors
/// Returns `CheckError` on duplicate names, undefined vars, unknown funcs,
/// wrong arity, BREAK outside LOOP, or an effect missing its idempotency key.
pub fn check_gpl(program: &GplProgram) -> Result<(), CheckError> {
  if program.version != 1 {
    return Err(CheckError::new("E_UNSUPPORTED_VERSION", "only version 1 is supported"));
  }
  if program.domain.is_empty() {
    return Err(CheckError::new("E_MISSING_DOMAIN", "DOMAIN must not be empty"));
  }
  let mut funcs = std::collections::BTreeMap::new();
  for func in &program.functions {
    if funcs.contains_key(&func.name) {
      return Err(CheckError::new("E_DUPLICATE_NAME", format!("duplicate function: {}", func.name)));
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for param in &func.params {
      if !seen.insert(param.clone()) {
        return Err(CheckError::new("E_DUPLICATE_PARAM", format!("duplicate param in {}: {param}", func.name)));
      }
    }
    funcs.insert(func.name.clone(), func.params.len());
  }
  // Check each function body with its params defined.
  for func in &program.functions {
    let defined: BTreeSet<String> = func.params.iter().cloned().collect();
    check_gpl_block(&func.body, &defined, &funcs, 0)?;
  }
  let empty = BTreeSet::new();
  check_gpl_block(&program.body, &empty, &funcs, 0)
}

#[cfg(test)]
mod gpl_checker_tests {
  use super::check_gpl;
  use entralith_ast::{GplExpr, GplProgram, GplStmt, Literal};
  fn prog(stmts: Vec<GplStmt>) -> GplProgram {
    GplProgram { domain: "FINANCE".to_string(), version: 1, functions: Vec::new(), body: stmts }
  }
  #[test]
  fn gpl_rejects_undefined_var() {
    let p = prog(vec![GplStmt::Expr(GplExpr::Ident("NOPE".to_string()))]);
    assert!(check_gpl(&p).is_err());
  }
  #[test]
  fn gpl_rejects_break_outside_loop() {
    let p = prog(vec![GplStmt::Break]);
    assert!(check_gpl(&p).is_err());
  }
  #[test]
  fn gpl_accepts_let_and_return() {
    let p = prog(vec![
      GplStmt::Let { name: "X".to_string(), value: GplExpr::Literal(Literal::Int(1)) },
      GplStmt::Return(GplExpr::Ident("X".to_string())),
    ]);
    assert!(check_gpl(&p).is_ok());
  }
}

