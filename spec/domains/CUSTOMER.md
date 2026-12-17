# Domain: CUSTOMER - v0.1.0

Owns: who you serve, relationship, contract, experience, support.

## Data owned
- Customer, vendor, employee as party
- Contract, terms, commitments

## Effects
- `CONTRACT(CUSTOMER / EMPLOYEE / VENDOR, AMOUNT, TERMS)` - first-class party + terms
- `NOTIFY(TO, CHANNEL, MESSAGE)` - tells the party what happened

## Rules
- CUSTOMER is first-class, not a bare string DESTINATION.
- CUSTOMER id is CUST-..., VENDOR is VENDOR-..., EMPLOYEE is EMP-...
- Every workflow is for someone, with a contract.

## Workflows touched
- LEAD_TO_CASH, ISSUE_TO_RESOLUTION, PLAN_TO_FULFILL, HIRE_TO_RETIRE (as EMPLOYEE)

## Examples
- Bank: borrower, Hospital: patient, Factory: buyer, Retail: shopper

## Stdlib
- `customer.valid_customer_id`, `customer.valid_vendor_id`, `customer.valid_contract_terms`
- See `crates/stdlib/src/customer.rs`
