
//! SUPPLY domain: what you buy, inventory, vendors, logistics. Owns stock truth.
//! See spec/domains/SUPPLY.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "supply.can_reserve".to_string(), fuel: 2, description: "can_reserve(available, requested) -> bool".to_string() },
    Builtin { name: "supply.can_allocate".to_string(), fuel: 2, description: "can_allocate(budget_minor, amount_minor) -> bool".to_string() }
  ]
}

/// Check if requested quantity can be reserved from available.
#[must_use]
pub fn can_reserve(available: i64, requested: i64) -> bool {
  requested > 0 && requested <= available
}

/// Check if amount can be allocated from budget.
#[must_use]
pub fn can_allocate(budget_minor: i64, amount_minor: i64) -> bool {
  amount_minor > 0 && amount_minor <= budget_minor
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reserve_checks() {
    assert!(can_reserve(100, 10));
    assert!(!can_reserve(5, 10));
    assert!(!can_reserve(100, 0));
  }
  #[test]
  fn allocate_checks() {
    assert!(can_allocate(100_000, 50_000));
    assert!(!can_allocate(10_000, 50_000));
  }

}