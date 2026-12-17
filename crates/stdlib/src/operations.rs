
//! OPERATIONS domain: how work gets done. Owns workflow state and execution.
//! See spec/domains/OPERATIONS.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "operations.is_terminal".to_string(), fuel: 1, description: "is_terminal(outcome) -> bool".to_string() },
    Builtin { name: "operations.requires_approval".to_string(), fuel: 1, description: "requires_approval(step_kind) -> bool".to_string() }
  ]
}

/// Check if an outcome is terminal: completed, rejected, escalated, expired, compensated, failed.
#[must_use]
pub fn is_terminal(outcome: &str) -> bool {
  matches!(outcome, "completed" | "rejected" | "escalated" | "expired" | "compensated" | "failed")
}

/// Check if a step kind needs approval gating. Transfer, reserve, allocate, contract, record do.
#[must_use]
pub fn requires_approval(kind: &str) -> bool {
  matches!(kind, "transfer" | "reserve" | "allocate" | "contract" | "record")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn terminal_outcomes() {
    assert!(is_terminal("completed"));
    assert!(is_terminal("rejected"));
    assert!(!is_terminal("waiting"));
  }
  #[test]
  fn gated_kinds() {
    assert!(requires_approval("transfer"));
    assert!(!requires_approval("notify"));
  }

}