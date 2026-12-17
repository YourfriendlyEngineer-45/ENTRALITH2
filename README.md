# ENTRALITH

Enterprise Transactional Language.

Full expansion: Enterprise Non-repudiable Transactional Replayable Audited Language for Idempotent Timed Handling.

Tagline: Transactions carved in stone.

## What it is

ENTRALITH starts as a declarative DSL for approvals, escalations, transfers, notifications, waiting, retries, compensations.
Later it grows to a GPL without breaking old DSL programs.

Runs on a deterministic Rust VM, embeddable in a host. Host owns all real IO.

Correctness beats convenience. Auditability beats cleverness. Boring beats fancy.

## The 7 Domains - Nouns

A domain owns one kind of truth. See `spec/domains/`.

- **PEOPLE** - who someone is, role, approval
- **FINANCE** - money, ledger, payments
- **OPERATIONS** - how work gets done
- **COMMERCIAL** - what you sell, pricing
- **CUSTOMER** - who you serve, contract, party. CONTRACT / CUSTOMER is first-class, not a bare DESTINATION.
- **SUPPLY** - what you buy, inventory
- **GOVERNANCE** - rules that say no, audit, escalation, compensation

## The 7 Workflows - Verbs

Workflows cross domains. See `spec/workflows.md` and `examples/workflows/`.

- **LEAD_TO_CASH** - someone wants to buy
- **PROCURE_TO_PAY** - someone needs something
- **HIRE_TO_RETIRE** - need a person
- **RECORD_TO_REPORT** - period ends
- **ISSUE_TO_RESOLUTION** - something broke / complaint
- **IDEA_TO_LAUNCH** - new idea
- **PLAN_TO_FULFILL** - forecast / demand

`examples/release_payment.entl` is the pay step inside PROCURE_TO_PAY, kept as the minimal example.

## Syntax

Syntax is ALL CAPS. File format is `*.entl`.

Example: `examples/workflows/procure_to_pay.entl`

```text
WORKFLOW PROCURE_TO_PAY V1:
  STEP REQUEST_APPROVAL = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "P2P-2026-001-REQUEST")
  STEP DECISION = AWAIT_APPROVAL(ID = REQUEST_APPROVAL.ID, TIMEOUT = "48H")
  IF DECISION == "APPROVED":
    STEP RESERVE_BUDGET = RESERVE(ITEM = "BUDGET-Q1", QUANTITY = 500, WAREHOUSE = "FINANCE")
    STEP PAY = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123")
    STEP NOTIF_PAID = NOTIFY(TO = "VENDOR-123", CHANNEL = "EMAIL", MESSAGE = "PAYMENT_SENT")
    STEP LEDGER = RECORD(LEDGER = "PAYABLES", AMOUNT = 500.00 USD, PERIOD = "2026-12")
  ELSE:
    STEP NOTIF_REJECTED = NOTIFY(TO = "FINANCE_TEAM", CHANNEL = "EMAIL", MESSAGE = "PROCUREMENT_REJECTED")
    STOP(OUTCOME = "REJECTED")
  ON PAY FAILED:
    COMPENSATE RELEASE_HOLD
    STEP NOTIF_FAIL = NOTIFY(TO = "FINANCE_TEAM", CHANNEL = "EMAIL", MESSAGE = "PAYMENT_FAILED")
    STEP ESC = ESCALATE(TO = "FINANCE_MANAGER", REASON = "PAYMENT_FAILED")
```

Effects are real, not comments: `NOTIFY`, `ESCALATE`, `RESERVE`, `ALLOCATE`, `CONTRACT`, `RECORD` all have inputs, outputs, errors, idempotency, compensation, capability. See `spec/effects.md`.

Lowercase outside strings and `#` comments is rejected by the lexer.

## Run

```sh
cargo run -p entralith-cli -- run-file examples/release_payment.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/lead_to_cash.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/procure_to_pay.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/hire_to_retire.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/record_to_report.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/issue_to_resolution.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/idea_to_launch.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl approved
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl fail-reserve
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl rejected
```

## Crates

- `entralith-ast` - AST types, including `WorkflowDef`
- `entralith-lexer` - Tokens only, ALL CAPS enforcement
- `entralith-parser` - Tokens to AST, `parse_workflow`
- `entralith-checker` - Checks
- `entralith-compiler` - AST to bytecode
- `entralith-vm` - Deterministic VM, effects, fuel, audit
- `entralith-host` - Host boundary, `FakeHost`, `Workflow`, `from_ast`
- `entralith-stdlib` - Stdlib, split by 7 Domains: `people`, `finance`, `operations`, `commercial`, `customer`, `supply`, `governance`
- `entralith-cli` - Binary `entralith`

## Rules

See `AGENTS.md`. That file wins over any request that conflicts with it.
