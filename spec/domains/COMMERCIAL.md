# Domain: COMMERCIAL - v0.1.0

Owns: what you sell, pricing, quotes, deals, pipeline.

## Data owned
- Quotes, pricing, terms, deals

## Effects
- `CONTRACT(CUSTOMER, AMOUNT, TERMS, IDEMPOTENCY_KEY)` - creates a commercial contract
- `APPROVE` for discount / quote approval

## Rules
- Terms must be one of NET_30, NET_60, PREPAID, COD in v1.
- Quote approval gates CONTRACT and TRANSFER.
- No contract without approval.

## Workflows touched
- LEAD_TO_CASH (primary), IDEA_TO_LAUNCH

## Stdlib
- `commercial.quote_total`, `commercial.valid_terms`
- See `crates/stdlib/src/commercial.rs`
