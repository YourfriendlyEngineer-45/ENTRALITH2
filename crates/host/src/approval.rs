//! Approval types. Approvals are first-class effects, not comments.

/// Newtype for approval ids.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApprovalId(pub String);

/// Decision kind. No implicit approval. Expired never auto-approves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecisionKind {
  /// Approved variant.
  Approved,
  /// Rejected variant.
  Rejected,
  /// Escalated variant.
  Escalated,
  /// Expired variant.
  Expired,
}

/// Request to create an approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
  /// Step id field.
  pub step_id: String,
  /// Requires role field.
  pub requires_role: String,
  /// Timeout secs field.
  pub timeout_secs: u64,
  /// Idempotency key field.
  pub idempotency_key: String,
  /// Amount minor field.
  pub amount_minor: i64,
  /// Currency field.
  pub currency: String,
  /// Requested by field.
  pub requested_by: String,
}

/// A decision made by a human (or a seeded test decision).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalDecision {
  /// Approval id field.
  pub approval_id: ApprovalId,
  /// Actor field.
  pub actor: String,
  /// Kind field.
  pub kind: ApprovalDecisionKind,
  /// Reason field.
  pub reason: String,
  /// Decided at unix field.
  pub decided_at_unix: u64,
}

impl ApprovalDecision {
  /// Helper for approved decisions in tests and CLI.
  #[must_use]
  pub fn approved(approval_id: ApprovalId, actor: impl Into<String>) -> Self {
    Self {
      approval_id,
      actor: actor.into(),
      kind: ApprovalDecisionKind::Approved,
      reason: "approved".to_string(),
      decided_at_unix: 1_700_000_000,
    }
  }

  /// Helper for rejected decisions.
  #[must_use]
  pub fn rejected(approval_id: ApprovalId, actor: impl Into<String>, reason: impl Into<String>) -> Self {
    Self {
      approval_id,
      actor: actor.into(),
      kind: ApprovalDecisionKind::Rejected,
      reason: reason.into(),
      decided_at_unix: 1_700_000_000,
    }
  }
}
