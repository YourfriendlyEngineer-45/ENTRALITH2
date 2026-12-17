# Effects Spec - v0.1.0

Every effect needs: inputs, outputs, errors, idempotency, compensation, capability.

## approve / request_approval

- Capability: `can_approve`
- Inputs: `step_id`, `requires_role`, `timeout_secs`, `amount_minor`, `currency`, `requested_by`, `idempotency_key`
- Outputs: `approval_id`
- Errors: `E_MISSING_ROLE`, `E_NO_DECISION` (on await, not request)
- Idempotency: key = `workflow_id + step_id + attempt`. Retry with same key returns same `approval_id`, no duplicate approval.
- Compensation: none. Approval itself has no side effect to undo. If workflow later fails, approval record stays for audit.
- Audit event: `effect="request_approval"`, actor="system", inputs=params, outputs=`approval_id`.

## await_approval

- Capability: `can_approve`
- Inputs: `approval_id`
- Outputs: `decision` = `approved` | `rejected` | `escalated` | `expired`, `actor`, `reason`
- Errors: `E_NO_DECISION` if no decision seeded / human has not decided yet. In production, this means "still waiting", not failure. Workflow stays in waiting state.
- Idempotency: awaiting twice with same approval_id returns same decision.
- Compensation: none.
- Branching: if decision != `approved`, workflow stops. No transfer. No compensation needed.
- Timeout: if `timeout_secs` elapsed and no decision, decision becomes `expired`. Expired never auto-approves. Workflow stops and escalates or waits for human review (per workflow config).

## transfer

- Capability: `can_transfer`
- Inputs: `amount_minor`, `currency`, `destination`, `idempotency_key`
- Outputs: `status` = `transferred` | `already_transferred`
- Errors: `E_TRANSFER_FAILED` (bank error, insufficient funds, etc.)
- Idempotency: key = `workflow_id + transfer step + attempt`. Retry returns `already_transferred`, does NOT double-transfer.
- Compensation: `compensate` with `name="release_hold"` (or `refund_transfer` in real system). See below.
- Audit: `effect="transfer"`, inputs=params, outputs=status, error_code if failed.

## compensate / release_hold

- Capability: `can_transfer` (or `can_compensate` in future)
- Inputs: `name`, `idempotency_key`
- Outputs: `compensation` = name
- Errors: `E_COMPENSATION_FAILED` (real host only, FakeHost never fails)
- Idempotency: same key runs compensation at most once.
- When it runs: only on failure path after transfer fails. Never on success path. Never on rejected approval.
- Audit: `effect="compensate"`, inputs=params, outputs=compensation name.

## Audit rules for all effects

- Every effect produces one AuditEvent: workflow_id, step_id, program_version, actor, timestamp from injected clock, effect, idempotency_key, inputs, outputs, error_code.
- Replay: same workflow + same inputs + same host decisions = identical audit vector.


## notify

- Capability: `can_notify`
- Inputs: `to`, `channel`, `message`, `idempotency_key`
- Outputs: `status` = `notified` | `already_notified`
- Errors: `E_NOTIFY_FAILED` (FakeHost only if fail_notify set, real host on channel error)
- Idempotency: same key returns `already_notified`, does not double-notify.
- Compensation: none. Notify is best-effort but audited. Failure does not trigger compensation in v1.
- Audit: `effect="notify"`, inputs=params, outputs=status.

## escalate

- Capability: `can_escalate`
- Inputs: `to`, `reason`, `idempotency_key`
- Outputs: `status` = `escalated` | `already_escalated`
- Errors: none in FakeHost.
- Idempotency: same key returns `already_escalated`.
- Compensation: none. Escalation is a governance action, not a side effect to undo.
- Audit: `effect="escalate"`.

## reserve

- Capability: `can_reserve`
- Inputs: `item`, `quantity`, `warehouse`, `idempotency_key`
- Outputs: `status` = `reserved` | `already_reserved`
- Errors: `E_RESERVE_FAILED` (insufficient stock)
- Idempotency: same key returns `already_reserved`, does not double-reserve.
- Compensation: `compensate` with name from ON FAILED, e.g. `RELEASE_RESERVATION`.
- Audit: `effect="reserve"`.

## allocate

- Capability: `can_allocate`
- Inputs: `budget`, `amount_minor`, `currency`, `project`, `idempotency_key`
- Outputs: `status` = `allocated` | `already_allocated`
- Errors: `E_ALLOCATE_FAILED` (budget exceeded)
- Idempotency: same key returns `already_allocated`.
- Compensation: `compensate` with name from ON FAILED, e.g. `RELEASE_BUDGET`.
- Audit: `effect="allocate"`.

## contract

- Capability: `can_contract`
- Inputs: `customer` | `employee` | `vendor`, `amount_minor`, `currency`, `terms`, `idempotency_key`
- Outputs: `status` = `contracted` | `already_contracted`
- Errors: `E_CONTRACT_FAILED` (invalid terms)
- Idempotency: same key returns `already_contracted`.
- Compensation: `compensate` with name from ON FAILED, e.g. `RELEASE_CONTRACT`.
- Audit: `effect="contract"`.

## record

- Capability: `can_record`
- Inputs: `ledger`, `amount_minor`, `currency`, `period`, `idempotency_key`
- Outputs: `status` = `recorded` | `already_recorded`
- Errors: `E_RECORD_FAILED` (ledger closed)
- Idempotency: same key returns `already_recorded`.
- Compensation: `compensate` with name from ON FAILED, e.g. `REOPEN_BOOKS`.
- Audit: `effect="record"`.
