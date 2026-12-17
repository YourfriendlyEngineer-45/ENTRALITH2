
//! FINANCE domain: money, ledger, payments. Owns what value moved.
//! See spec/domains/FINANCE.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "finance.amount_minor".to_string(), fuel: 1, description: "amount_minor('500.00') -> int minor units".to_string() },
    Builtin { name: "finance.valid_currency".to_string(), fuel: 1, description: "valid_currency('USD') -> bool".to_string() }
  ]
}

/// Parse decimal string "500.00" to minor units (cents). Returns None on bad input.
#[must_use]
pub fn amount_minor(decimal: &str) -> Option<i64> {
  let parts: Vec<&str> = decimal.split('.').collect();
  if parts.len() == 1 {
    let dollars: i64 = parts[0].parse().ok()?;
    dollars.checked_mul(100)
  } else if parts.len() == 2 {
    let dollars: i64 = parts[0].parse().ok()?;
    let cents: i64 = match parts[1].len() {
      0 => 0,
      1 => parts[1].parse::<i64>().ok()?.checked_mul(10)?,
      2 => parts[1].parse().ok()?,
      _ => parts[1][..2].parse().ok()?,
    };
    dollars.checked_mul(100)?.checked_add(cents)
  } else {
    None
  }
}

/// Check currency is 3-letter ALL CAPS.
#[must_use]
pub fn valid_currency(currency: &str) -> bool {
  currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn amount_minor_parses() {
    assert_eq!(amount_minor("500.00"), Some(50_000));
    assert_eq!(amount_minor("500"), Some(50_000));
  }
  #[test]
  fn currency_checks() {
    assert!(valid_currency("USD"));
    assert!(!valid_currency("usd"));
    assert!(!valid_currency("US"));
  }

}
