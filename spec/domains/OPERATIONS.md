# Domain: OPERATIONS - v0.1.0

Owns: how work actually gets done, production, delivery, execution, quality.

## Data owned
- Workflow state, step state, outcomes
- Execution history, audit

## Effects
- `WORKFLOW`, `STEP`, `IF`, `ON FAILED`, `STOP` - control flow
- All other effects run inside OPERATIONS

## Rules
- Deterministic: same inputs + same host decisions = identical audit.
- Fuel limits, no infinite loops.
- Fail-closed: on timeout, stop, do not auto-approve, do not auto-transfer.

## Workflows touched
- All 7 workflows run on OPERATIONS.

## Stdlib
- `operations.is_terminal`, `operations.requires_approval`
- See `crates/stdlib/src/operations.rs`
