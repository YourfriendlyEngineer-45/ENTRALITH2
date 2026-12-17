
//! PEOPLE domain: identity, roles, approvals. Owns who can act.
//! See spec/domains/PEOPLE.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "people.requires_role".to_string(), fuel: 1, description: "requires_role(role) -> bool, true if role is non-empty".to_string() },
    Builtin { name: "people.timeout_secs".to_string(), fuel: 1, description: "timeout_secs('48H') -> int seconds".to_string() }
  ]
}

/// Check a role is non-empty and ALL CAPS.
/// Returns true if role is valid.
#[must_use]
pub fn valid_role(role: &str) -> bool {
  !role.is_empty() && role.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
}

/// Parse a timeout like "48H" to seconds. Returns 0 on bad input.
#[must_use]
pub fn timeout_secs(timeout: &str) -> i64 {
  let s = timeout.trim();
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn valid_role_rejects_empty_and_lowercase() {
    assert!(valid_role("FINANCE_APPROVER"));
    assert!(!valid_role(""));
    assert!(!valid_role("finance_approver"));
  }
  #[test]
  fn timeout_parses_48h() {
    assert_eq!(timeout_secs("48H"), 172_800);
    assert_eq!(timeout_secs("24H"), 86_400);
  }

}
