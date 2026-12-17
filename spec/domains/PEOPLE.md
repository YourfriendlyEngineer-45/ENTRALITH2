# Domain: PEOPLE - v0.1.0

Owns: who someone is, what role they have, what they can approve, onboarding, offboarding.

## Data owned
- Identity, role, capability
- Approval requests, decisions, actors

## Effects
- `APPROVE(REQUIRES_ROLE, TIMEOUT, AMOUNT, IDEMPOTENCY_KEY)` - creates approval, returns approval_id
- `AWAIT_APPROVAL(ID, TIMEOUT)` - waits for human decision, never auto-approves on timeout

## Rules
- Expired never auto-approves.
- No approval = no transfer, no reserve, no allocate, no contract, no record.
- Every approval is audited with actor, reason, timestamp.

## Workflows touched
- HIRE_TO_RETIRE (primary), all workflows need an approver from here.

## Examples
- Bank: FINANCE_APPROVER, RISK_OFFICER
- Hospital: DOCTOR, NURSE, PHARMACIST
- Factory: OPERATOR, QA_LEAD

## Stdlib
- `people.requires_role`, `people.timeout_secs`, `people.valid_role`
- See `crates/stdlib/src/people.rs`
