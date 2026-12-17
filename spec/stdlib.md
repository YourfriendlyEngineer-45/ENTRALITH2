# Stdlib Spec - v0.1.0

Every builtin needs: signature, errors, fuel, example.
Organized by 7 Domains. See spec/domains/ for each domain.

| Builtin | Signature | Fuel | Errors |
| --- | --- | --- | --- |
| len | len(list) -> int | 2 | E_TYPE_MISMATCH |
| people.requires_role | requires_role(role) -> bool | 1 | none |
| people.timeout_secs | timeout_secs("48H") -> int | 1 | none |
| finance.amount_minor | amount_minor("500.00") -> int | 1 | none |
| finance.valid_currency | valid_currency("USD") -> bool | 1 | none |
| operations.is_terminal | is_terminal(outcome) -> bool | 1 | none |
| operations.requires_approval | requires_approval(kind) -> bool | 1 | none |
| commercial.quote_total | quote_total(amount_minor, quantity) -> int | 2 | E_OVERFLOW |
| commercial.valid_terms | valid_terms("NET_30") -> bool | 1 | none |
| customer.valid_customer_id | valid_customer_id("CUST-123") -> bool | 1 | none |
| customer.valid_contract_terms | valid_contract_terms("NET_30") -> bool | 1 | none |
| supply.can_reserve | can_reserve(available, requested) -> bool | 2 | none |
| supply.can_allocate | can_allocate(budget_minor, amount_minor) -> bool | 2 | none |
| governance.is_expired | is_expired(now, deadline) -> bool | 2 | none |
| governance.needs_escalation | needs_escalation(decision, elapsed) -> bool | 2 | none |

Do not invent builtins to make examples compile.
