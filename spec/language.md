# Language Spec - ENTRALITH v0.1.0

# Language Spec - v0.1.0

## Versioning
Language version, bytecode version, stdlib version travel together. New syntax is opt-in by version.

## Syntax Is ALL CAPS

All keywords, step ids, param names, and enum values in source are UPPER_SNAKE_CASE.
The lexer rejects any lowercase `a-z` outside string literals and `#` comments with `E_NOT_ALL_CAPS`.
String contents are data, not syntax, and may be any case, but examples use ALL CAPS for enum-like values.

Keywords: WORKFLOW, STEP, APPROVE, AWAIT_APPROVAL, TRANSFER, NOTIFY, ESCALATE, RESERVE, ALLOCATE, CONTRACT, RECORD, COMPENSATE, IF, ELSE, ON, FAILED, STOP, LET

Organized by 7 Domains, see spec/domains/: PEOPLE, FINANCE, OPERATIONS, COMMERCIAL, CUSTOMER, SUPPLY, GOVERNANCE.
Workflows, see spec/workflows.md: LEAD_TO_CASH, PROCURE_TO_PAY, HIRE_TO_RETIRE, RECORD_TO_REPORT, ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, PLAN_TO_FULFILL.

Example: `examples/release_payment.entl`

```text
WORKFLOW RELEASE_PAYMENT V1:
  STEP REQUEST = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-2026-001-RELEASE")
  STEP DECISION = AWAIT_APPROVAL(ID = REQUEST.ID, TIMEOUT = "48H")
  IF DECISION == "APPROVED":
    STEP TRANSFER = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123")
  ELSE:
    STOP(OUTCOME = "REJECTED")
  ON TRANSFER FAILED:
    COMPENSATE RELEASE_HOLD
```

Semantics:
- APPROVE creates approval, returns approval_id.
- AWAIT_APPROVAL waits for human decision. If REJECTED / ESCALATED / EXPIRED, stop, no transfer, no compensation.
- TRANSFER only if APPROVED.
- COMPENSATE only if TRANSFER fails.
- All steps have idempotency keys from workflow_id + step_id + attempt.

## Grammar (simplified)

```
WORKFLOW <NAME> V<version> :
  STEP <ID> = APPROVE ( <PARAMS> )
  STEP <ID> = AWAIT_APPROVAL ( <PARAMS> )
  IF <ID> == "<STRING>" :
    STEP <ID> = TRANSFER ( <PARAMS> )
  STEP <ID> = NOTIFY ( <PARAMS> )
  STEP <ID> = ESCALATE ( <PARAMS> )
  STEP <ID> = RESERVE ( <PARAMS> )
  STEP <ID> = ALLOCATE ( <PARAMS> )
  STEP <ID> = CONTRACT ( <PARAMS> )
  STEP <ID> = RECORD ( <PARAMS> )
  ELSE :
    STOP ( OUTCOME = "<STRING>" )
  ON <ID> FAILED :
    COMPENSATE <NAME>

PARAMS = NAME = VALUE ( , NAME = VALUE )*
VALUE = "STRING" | INT | DECIMAL CURRENCY | IDENT | STEP.FIELD
```

## GPL evolution
DSL workflows parse via parse_workflow -> WorkflowDef -> host Workflow via from_ast.
GPL programs compile to bytecode via EffectVm. Both share EffectRequest/Response and AuditEvent.

## GPL (DOMAIN / FUNCTION / LET / IF / LOOP) - v0.1.0

GPL is the general-purpose front-end. DSL is still supported. GPL compiles to
the same Bytecode + EffectVm, so one backend runs both.

```text
DOMAIN FINANCE:
  FUNCTION CALC_TAX(AMOUNT):
    RETURN AMOUNT * 10 / 100
  END
  LET APPROVAL = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-001")
  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = "48H", IDEMPOTENCY_KEY = "PAY-001-AWAIT")
  LET DECISION = DECISION_MAP.DECISION
  IF DECISION == "APPROVED":
    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123", IDEMPOTENCY_KEY = "PAY-001-XFER")
    RETURN T.STATUS
  ELSE:
    RETURN "REJECTED"
  END
```

Rules:
- ALL CAPS, same lexer rule as DSL. Blocks close with END.
- FUNCTION NAME(P1, P2): body END. RETURN in a FUNCTION returns to the caller.
  RETURN in the main body is the program result.
- LET defines, NAME = expr reassigns. IF / LOOP need Bool conds.
- Effects are expressions: TRANSFER(...) evaluates to the host outputs Map.
  Pick fields with DOT: APPROVAL.APPROVAL_ID, DECISION_MAP.DECISION.
- Money: 500.00 USD is Money(minor=50000, currency=USD). Bare decimals
  without a currency are rejected. No float, ever.
- Every effect except AWAIT_APPROVAL must carry IDEMPOTENCY_KEY.
  APPROVE must also carry REQUIRES_ROLE and TIMEOUT.
- LOOP is bounded by fuel: every opcode charges fuel, infinite loops
  end with E_FUEL_EXHAUSTED, never hang.
