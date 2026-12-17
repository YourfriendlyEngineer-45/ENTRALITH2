# Domain: GOVERNANCE - v0.1.0

Owns: risk, compliance, audit, security, policy. The rules that say no.

## Data owned
- Policy, audit events, escalations, compensations

## Effects
- `ESCALATE(TO, REASON, IDEMPOTENCY_KEY)` - escalates to higher role, audited
- `COMPENSATE <NAME>` - undoes a side effect, runs only on failure
- `STOP(OUTCOME)` - stops workflow with outcome
- `NOTIFY` on failure is also GOVERNANCE, it proves you told someone

## Rules
- Audit is proof: every effect produces one AuditEvent.
- Replay identical audit if inputs + host decisions identical.
- Expired never auto-approves, it escalates or stops.
- Compensation only on failure, never on success, never on rejected approval.

## Workflows touched
- All 7 workflows. GOVERNANCE is the only domain that touches every workflow.

## Stdlib
- `governance.is_expired`, `governance.needs_escalation`
- See `crates/stdlib/src/governance.rs`
