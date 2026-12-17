//! Effects, audit events, and VM outcomes.
//! The VM never does IO. It yields an EffectRequest, the host resolves it,
//! then the VM resumes with an EffectResponse. This makes replay deterministic.

use crate::{error::Error, value::Value};
use std::collections::BTreeMap;

/// A request from VM to host. Host must resolve it deterministically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectRequest {
  /// Effect field.
  pub effect: String,
  /// Step id field.
  pub step_id: String,
  /// Idempotency key field.
  pub idempotency_key: String,
  /// Inputs field.
  pub inputs: BTreeMap<String, Value>,
}

impl EffectRequest {
  /// Create an effect request.
  #[must_use]
  pub fn new(
    effect: impl Into<String>,
    step_id: impl Into<String>,
    idempotency_key: impl Into<String>,
    inputs: BTreeMap<String, Value>,
  ) -> Self {
    Self { effect: effect.into(), step_id: step_id.into(), idempotency_key: idempotency_key.into(), inputs }
  }
}

/// A response from host to VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectResponse {
  /// Outputs field.
  pub outputs: BTreeMap<String, Value>,
  /// Error field.
  pub error: Option<Error>,
}

impl EffectResponse {
  /// Success response.
  #[must_use]
  pub fn ok(outputs: BTreeMap<String, Value>) -> Self {
    Self { outputs, error: None }
  }
  /// Failure response.
  #[must_use]
  pub fn err(error: Error) -> Self {
    Self { outputs: BTreeMap::new(), error: Some(error) }
  }
}

/// Outcome of running a VM until it needs an effect, completes, or fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmOutcome {
  /// Completed variant.
  Completed(Value),
  /// NeedEffect variant.
  NeedEffect(EffectRequest),
  /// Failed variant.
  Failed(Error),
}

/// Append-only audit event. Logs are for debugging. Audit events are for proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
  /// Workflow id field.
  pub workflow_id: String,
  /// Step id field.
  pub step_id: String,
  /// Program version field.
  pub program_version: u32,
  /// Actor field.
  pub actor: String,
  /// Timestamp unix field.
  pub timestamp_unix: u64,
  /// Effect field.
  pub effect: String,
  /// Idempotency key field.
  pub idempotency_key: String,
  /// Inputs field.
  pub inputs: BTreeMap<String, Value>,
  /// Outputs field.
  pub outputs: BTreeMap<String, Value>,
  /// Error code field.
  pub error_code: Option<String>,
}

impl AuditEvent {
  /// Create an audit event.
  #[must_use]
  pub fn new(
    workflow_id: impl Into<String>,
    step_id: impl Into<String>,
    program_version: u32,
    actor: impl Into<String>,
    timestamp_unix: u64,
    effect: impl Into<String>,
    idempotency_key: impl Into<String>,
    inputs: BTreeMap<String, Value>,
    outputs: BTreeMap<String, Value>,
    error_code: Option<String>,
  ) -> Self {
    Self {
      workflow_id: workflow_id.into(),
      step_id: step_id.into(),
      program_version,
      actor: actor.into(),
      timestamp_unix,
      effect: effect.into(),
      idempotency_key: idempotency_key.into(),
      inputs,
      outputs,
      error_code,
    }
  }
}
