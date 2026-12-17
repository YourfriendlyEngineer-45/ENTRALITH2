# Workflows Spec - ENTRALITH v0.1.0

Workflows are the verbs. Domains are the nouns. A workflow crosses domains.
A domain owns one kind of truth. See spec/domains/ for domains.

## The 7 Workflows

| Workflow | File | Trigger | Main domains |
| --- | --- | --- | --- |
| LEAD_TO_CASH | examples/workflows/lead_to_cash.entl | Someone wants to buy | COMMERCIAL, CUSTOMER, FINANCE, GOVERNANCE |
| PROCURE_TO_PAY | examples/workflows/procure_to_pay.entl | Someone needs something | SUPPLY, FINANCE, GOVERNANCE, PEOPLE |
| HIRE_TO_RETIRE | examples/workflows/hire_to_retire.entl | Need a person | PEOPLE, FINANCE, GOVERNANCE |
| RECORD_TO_REPORT | examples/workflows/record_to_report.entl | Period ends | FINANCE, GOVERNANCE |
| ISSUE_TO_RESOLUTION | examples/workflows/issue_to_resolution.entl | Something broke / complaint | CUSTOMER, OPERATIONS, GOVERNANCE, SUPPLY |
| IDEA_TO_LAUNCH | examples/workflows/idea_to_launch.entl | New idea | COMMERCIAL, OPERATIONS, FINANCE, GOVERNANCE |
| PLAN_TO_FULFILL | examples/workflows/plan_to_fulfill.entl | Forecast / demand | OPERATIONS, SUPPLY, CUSTOMER, FINANCE |

## Shape (v1, single approval gate)

Every workflow in v1 has exactly one APPROVE + one AWAIT_APPROVAL gate.
All gated effects (TRANSFER, RESERVE, ALLOCATE, CONTRACT, RECORD) run only if APPROVED.
ON REJECTED: run NOTIFY in ELSE, then STOP. No transfer, no compensation.
ON FAILED: run COMPENSATE + NOTIFY + ESCALATE, return outcome "compensated".

```
WORKFLOW <NAME> V1:
  STEP <APPROVE> = APPROVE(...)
  STEP <DECISION> = AWAIT_APPROVAL(ID = <APPROVE>.ID, TIMEOUT = "...")
  IF <DECISION> == "APPROVED":
    STEP ... = CONTRACT / TRANSFER / RESERVE / ALLOCATE / RECORD / NOTIFY
  ELSE:
    STEP ... = NOTIFY(TO = ..., MESSAGE = "..._REJECTED")
    STOP(OUTCOME = "REJECTED")
  ON <GATED_STEP> FAILED:
    COMPENSATE <NAME>
    STEP ... = NOTIFY(...)
    STEP ... = ESCALATE(...)
```

## RELEASE_PAYMENT

`examples/release_payment.entl` is not a full workflow. It is the pay step inside PROCURE_TO_PAY.
Keep it as the minimal example for parser + host + replay tests.

## Outcomes

- completed: all gated effects succeeded
- rejected: approval rejected, no transfer, notify in ELSE ran
- escalated: approval escalated
- expired: approval expired, never auto-approves
- compensated: gated effect failed, ON FAILED ran
- failed: host error, no decision, etc.

## Audit

Every effect produces one AuditEvent. Replay with same inputs + same host decisions = identical audit vector.
