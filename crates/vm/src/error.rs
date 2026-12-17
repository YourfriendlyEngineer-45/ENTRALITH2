//! Typed VM errors. No string-only errors, no panics.

use std::fmt;

/// Typed VM error with stable code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
  code: String,
  message: String,
  instruction_offset: Option<usize>,
  step_id: Option<String>,
}

impl Error {
  /// Create a new error.
  ///
  /// # Errors
  /// This constructor never fails. It only builds the error value.
  #[must_use]
  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
    Self { code: code.into(), message: message.into(), instruction_offset: None, step_id: None }
  }

  /// Attach instruction offset.
  #[must_use]
  pub fn with_offset(mut self, offset: usize) -> Self {
    self.instruction_offset = Some(offset);
    self
  }

  /// Attach step id.
  #[must_use]
  pub fn with_step(mut self, step_id: impl Into<String>) -> Self {
    self.step_id = Some(step_id.into());
    self
  }

  /// Stable error code, e.g. `E_FUEL_EXHAUSTED`.
  #[must_use]
  pub fn code(&self) -> &str {
    &self.code
  }
}

impl fmt::Display for Error {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}: {}", self.code, self.message)
  }
}

impl std::error::Error for Error {}
