
//! COMMERCIAL domain: what you sell, pricing, quotes. Owns commercial terms.
//! See spec/domains/COMMERCIAL.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "commercial.quote_total".to_string(), fuel: 2, description: "quote_total(amount_minor, quantity) -> int".to_string() },
    Builtin { name: "commercial.valid_terms".to_string(), fuel: 1, description: "valid_terms('NET_30') -> bool".to_string() }
  ]
}

/// Compute quote total: amount_minor * quantity. Returns None on overflow.
#[must_use]
pub fn quote_total(amount_minor: i64, quantity: i64) -> Option<i64> {
  amount_minor.checked_mul(quantity)
}

/// Check terms are known: NET_30, NET_60, PREPAID, COD.
#[must_use]
pub fn valid_terms(terms: &str) -> bool {
  matches!(terms, "NET_30" | "NET_60" | "PREPAID" | "COD")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn quote_total_multiplies() {
    assert_eq!(quote_total(50_000, 2), Some(100_000));
  }
  #[test]
  fn terms_check() {
    assert!(valid_terms("NET_30"));
    assert!(!valid_terms("NET_90"));
  }

}
