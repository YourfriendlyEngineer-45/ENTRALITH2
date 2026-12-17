# Domain: FINANCE - v0.1.0

Owns: money, ledger, budgets, invoices, payments, close.

## Data owned
- Ledger, balances, invoices, payments
- Amounts in minor units, currency, never f64

## Effects
- `TRANSFER(AMOUNT, DESTINATION, IDEMPOTENCY_KEY)` - moves value, idempotent
- `RECORD(LEDGER, AMOUNT, PERIOD, IDEMPOTENCY_KEY)` - records a ledger entry, idempotent

## Rules
- Money is never f64. Minor units + currency.
- Transfer only if APPROVED.
- Transfer failure triggers COMPENSATE, never silent retry that double-pays.
- Record failure triggers COMPENSATE.

## Workflows touched
- LEAD_TO_CASH, PROCURE_TO_PAY, RECORD_TO_REPORT, PLAN_TO_FULFILL

## Stdlib
- `finance.amount_minor`, `finance.valid_currency`
- See `crates/stdlib/src/finance.rs`
