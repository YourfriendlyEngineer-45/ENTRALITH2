//! Closed Value enum. No stringly typed values.

use std::{collections::BTreeMap, fmt};

/// Newtype for workflow ids. Never a raw String.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkflowId(pub String);

/// Fixed-point decimal. Never f64 for money or quantities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Decimal {
  scaled: i128,
  scale: u32,
}

impl Decimal {
  /// Create from scaled integer and scale.
  #[must_use]
  pub const fn new(scaled: i128, scale: u32) -> Self {
    Self { scaled, scale }
  }
  /// Scaled integer value.
  #[must_use]
  pub const fn scaled(&self) -> i128 {
    self.scaled
  }
  /// Scale, e.g. 2 for cents.
  #[must_use]
  pub const fn scale(&self) -> u32 {
    self.scale
  }
}

/// Money: minor units + currency. Never float.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money {
  minor: i64,
  currency: String,
}

impl Money {
  /// Create money. Minor = cents for USD, etc.
  ///
  /// # Errors
  /// Returns `String` error if currency is empty.
  pub fn new(minor: i64, currency: impl Into<String>) -> Result<Self, String> {
    let currency = currency.into();
    if currency.is_empty() {
      return Err("currency must not be empty".to_string());
    }
    Ok(Self { minor, currency })
  }

  /// Minor units, e.g. cents.
  #[must_use]
  pub const fn minor(&self) -> i64 {
    self.minor
  }
  /// Currency code, e.g. USD.
  #[must_use]
  pub fn currency(&self) -> &str {
    &self.currency
  }
  /// Checked subtract. None on currency mismatch or overflow.
  #[must_use]
  pub fn checked_sub(&self, other: &Self) -> Option<Self> {
    if self.currency != other.currency {
      return None;
    }
    self.minor.checked_sub(other.minor).map(|minor| Self { minor, currency: self.currency.clone() })
  }
  /// Checked add. No overflow panic.
  #[must_use]
  pub fn checked_add(&self, other: &Self) -> Option<Self> {
    if self.currency != other.currency {
      return None;
    }
    self.minor.checked_add(other.minor).map(|minor| Self { minor, currency: self.currency.clone() })
  }
}

/// Date. Never a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
  year: u32,
  month: u32,
  day: u32,
}

impl Date {
  /// Year.
  #[must_use]
  pub const fn year(&self) -> u32 {
    self.year
  }
  /// Month, 1..=12.
  #[must_use]
  pub const fn month(&self) -> u32 {
    self.month
  }
  /// Day, 1..=31.
  #[must_use]
  pub const fn day(&self) -> u32 {
    self.day
  }
  /// Create a date with validation.
  ///
  /// # Errors
  /// Returns error string if month/day out of range.
  pub fn new(year: u32, month: u32, day: u32) -> Result<Self, String> {
    if !(1..=12).contains(&month) {
      return Err("month must be 1..=12".to_string());
    }
    if !(1..=31).contains(&day) {
      return Err("day must be 1..=31".to_string());
    }
    Ok(Self { year, month, day })
  }
}

/// Closed value enum for the VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
  /// Null variant.
  Null,
  /// Bool variant.
  Bool(bool),
  /// Int variant.
  Int(i64),
  /// Decimal variant.
  Decimal(Decimal),
  /// Str variant.
  Str(String),
  /// Money variant.
  Money(Money),
  /// Date variant.
  Date(Date),
  /// List variant.
  List(Vec<Value>),
  /// Map variant.
  Map(BTreeMap<String, Value>),
}

impl fmt::Display for Value {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Null => write!(f, "null"),
      Self::Bool(b) => write!(f, "{b}"),
      Self::Int(i) => write!(f, "{i}"),
      Self::Decimal(d) => write!(f, "decimal({},{})", d.scaled(), 0),
      Self::Str(s) => write!(f, "{s}"),
      Self::Money(m) => write!(f, "money({:?})", m),
      Self::Date(d) => write!(f, "date({:?})", d),
      Self::List(l) => write!(f, "list(len={})", l.len()),
      Self::Map(m) => write!(f, "map(len={})", m.len()),
    }
  }
}
