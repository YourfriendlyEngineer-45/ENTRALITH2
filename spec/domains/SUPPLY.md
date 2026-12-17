# Domain: SUPPLY - v0.1.0

Owns: what you buy, inventory, vendors, logistics, stock.

## Data owned
- Inventory, stock, warehouse, budget, capacity

## Effects
- `RESERVE(ITEM, QUANTITY, WAREHOUSE, IDEMPOTENCY_KEY)` - reserves stock, idempotent, fails if insufficient
- `ALLOCATE(BUDGET, AMOUNT, PROJECT, IDEMPOTENCY_KEY)` - allocates budget / capacity, idempotent

## Rules
- Reserve fails if requested > available, triggers COMPENSATE.
- Allocate fails if amount > budget, triggers COMPENSATE.
- Reserve and Allocate are gated by APPROVED.

## Workflows touched
- PROCURE_TO_PAY, PLAN_TO_FULFILL, ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, HIRE_TO_RETIRE (headcount)

## Stdlib
- `supply.can_reserve`, `supply.can_allocate`
- See `crates/stdlib/src/supply.rs`
