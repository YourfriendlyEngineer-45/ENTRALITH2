//! Fuel accounting. Every run has a limit.

use crate::error::Error;

/// Fuel meter. Infinite loops must end with fuel exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fuel {
  remaining: u64,
  limit: u64,
}

impl Fuel {
  /// Create fuel with limit.
  #[must_use]
  pub const fn new(limit: u64) -> Self {
    Self { remaining: limit, limit }
  }

  /// Remaining fuel.
  #[must_use]
  pub const fn remaining(&self) -> u64 {
    self.remaining
  }

  /// Charge fuel.
  ///
  /// # Errors
  /// Returns `E_FUEL_EXHAUSTED` if not enough fuel remains.
  pub fn charge(&mut self, amount: u64) -> Result<(), Error> {
    if amount > self.remaining {
      return Err(Error::new("E_FUEL_EXHAUSTED", "fuel exhausted"));
    }
    self.remaining -= amount;
    Ok(())
  }

  /// Original limit.
  #[must_use]
  pub const fn limit(&self) -> u64 {
    self.limit
  }
}
