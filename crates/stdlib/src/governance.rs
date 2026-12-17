
//! GOVERNANCE domain: risk, compliance, audit, security. Owns rules that say no.
//! See spec/domains/GOVERNANCE.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "governance.is_expired".to_string(), fuel: 2, description: "is_expired(now, deadline) -> bool".to_string() },
    Builtin { name: "governance.needs_escalation".to_string(), fuel: 2, description: "needs_escalation(decision, elapsed_secs) -> bool".to_string() }
  ]
}

/// Check if now is past deadline. Both are unix seconds.
#[must_use]
pub fn is_expired(now_unix: u64, deadline_unix: u64) -> bool {
  now_unix > deadline_unix
}

/// Check if a decision needs escalation: expired or escalated kind.
#[must_use]
pub fn needs_escalation(decision: &str, _elapsed_secs: u64) -> bool {
  matches!(decision, "expired" | "escalated")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn expired_checks() {
    assert!(is_expired(200, 100));
    assert!(!is_expired(50, 100));
  }
  #[test]
  fn escalation_checks() {
    assert!(needs_escalation("expired", 0));
    assert!(!needs_escalation("approved", 0));
  }

}