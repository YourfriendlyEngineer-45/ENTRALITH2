
//! CUSTOMER domain: who you serve, relationship, contract. Owns customer truth.
//! See spec/domains/CUSTOMER.md.

use crate::Builtin;

/// List builtins for this domain.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn builtins() -> Vec<Builtin> {
  vec![
    Builtin { name: "customer.valid_customer_id".to_string(), fuel: 1, description: "valid_customer_id('CUST-123') -> bool".to_string() },
    Builtin { name: "customer.valid_contract_terms".to_string(), fuel: 1, description: "valid_contract_terms('NET_30') -> bool".to_string() }
  ]
}

/// Check customer id starts with CUST- and has a suffix.
#[must_use]
pub fn valid_customer_id(customer_id: &str) -> bool {
  customer_id.starts_with("CUST-") && customer_id.len() > 5
}

/// Check contract terms are known. Same set as COMMERCIAL, customer view.
#[must_use]
pub fn valid_contract_terms(terms: &str) -> bool {
  matches!(terms, "NET_30" | "NET_60" | "PREPAID" | "COD")
}

/// Check vendor id starts with VENDOR-.
#[must_use]
pub fn valid_vendor_id(vendor_id: &str) -> bool {
  vendor_id.starts_with("VENDOR-") && vendor_id.len() > 7
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn customer_id_checks() {
    assert!(valid_customer_id("CUST-789"));
    assert!(!valid_customer_id("789"));
  }
  #[test]
  fn vendor_id_checks() {
    assert!(valid_vendor_id("VENDOR-123"));
    assert!(!valid_vendor_id("123"));
  }

}
