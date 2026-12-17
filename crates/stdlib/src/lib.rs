#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Builtins registry, organized by 7 Domains.
//! Every builtin must be in spec/stdlib.md and spec/domains/<DOMAIN>.md.
//!
//! Domains:
//! - PEOPLE: who can act
//! - FINANCE: what value moved
//! - OPERATIONS: how work gets done
//! - COMMERCIAL: what you sell
//! - CUSTOMER: who you serve
//! - SUPPLY: what you buy and hold
//! - GOVERNANCE: rules that say no
//!
//! Workflows (see spec/workflows.md) cross domains:
//! LEAD_TO_CASH, PROCURE_TO_PAY, HIRE_TO_RETIRE, RECORD_TO_REPORT,
//! ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, PLAN_TO_FULFILL.

pub mod commercial;
pub mod customer;
pub mod finance;
pub mod governance;
pub mod operations;
pub mod people;
pub mod supply;

use entralith_vm::{value::Value, Error};

/// A builtin spec. Name, fuel, and description must match spec/stdlib.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builtin {
  /// Name field.
  pub name: String,
  /// Fuel field.
  pub fuel: u64,
  /// Description field.
  pub description: String,
}

/// List all builtins across all 7 Domains.
///
/// # Errors
/// This function never fails. It only lists registry.
#[must_use]
pub fn list_builtins() -> Vec<Builtin> {
  let mut all = Vec::new();
  all.extend(people::builtins());
  all.extend(finance::builtins());
  all.extend(operations::builtins());
  all.extend(commercial::builtins());
  all.extend(customer::builtins());
  all.extend(supply::builtins());
  all.extend(governance::builtins());
  // Legacy len builtin kept for backwards compat.
  all.push(Builtin { name: "len".to_string(), fuel: 2, description: "len(list) -> int".to_string() });
  all
}

/// List builtins for one domain, by domain name (PEOPLE, FINANCE, etc.).
/// Returns empty vec for unknown domain.
#[must_use]
pub fn list_builtins_for_domain(domain: &str) -> Vec<Builtin> {
  match domain {
    "PEOPLE" => people::builtins(),
    "FINANCE" => finance::builtins(),
    "OPERATIONS" => operations::builtins(),
    "COMMERCIAL" => commercial::builtins(),
    "CUSTOMER" => customer::builtins(),
    "SUPPLY" => supply::builtins(),
    "GOVERNANCE" => governance::builtins(),
    _ => Vec::new(),
  }
}

/// Implement `len` builtin.
///
/// # Errors
/// Returns `E_TYPE_MISMATCH` if arg is not a list.
pub fn builtin_len(arg: &Value) -> Result<Value, Error> {
  match arg {
    Value::List(l) => {
      let n = i64::try_from(l.len()).map_err(|_| Error::new("E_OVERFLOW", "list too large"))?;
      Ok(Value::Int(n))
    },
    _ => Err(Error::new("E_TYPE_MISMATCH", "len expects a list")),
  }
}

#[cfg(test)]
mod tests {
  use super::{builtin_len, list_builtins, list_builtins_for_domain};
  use entralith_vm::value::Value;
  #[test]
  fn len_works() {
    let v = Value::List(vec![Value::Int(1), Value::Int(2)]);
    let out = builtin_len(&v).expect("len");
    assert_eq!(out, Value::Int(2));
  }
  #[test]
  fn lists_all_domains() {
    let all = list_builtins();
    // 2 per domain * 7 = 14 + 1 legacy len = 15
    assert_eq!(all.len(), 15);
    assert!(all.iter().any(|b| b.name == "people.requires_role"));
    assert!(all.iter().any(|b| b.name == "finance.amount_minor"));
    assert!(all.iter().any(|b| b.name == "supply.can_reserve"));
    assert!(all.iter().any(|b| b.name == "governance.is_expired"));
  }
  #[test]
  fn lists_per_domain() {
    assert_eq!(list_builtins_for_domain("PEOPLE").len(), 2);
    assert_eq!(list_builtins_for_domain("SUPPLY").len(), 2);
    assert!(list_builtins_for_domain("UNKNOWN").is_empty());
  }
}
