# ENTRALITH DNA — Core Law
Tagline: transactions carved in stone.

1. Spec = Code = Audit. One file is the spec, the code, and the audit trail.
2. One File Truth. One `.entl` file per workflow. No hidden config.
3. No float money. Money is integer minor units + currency. Never float.
4. Every effect carries IDEMPOTENCY_KEY. Same key = same result, never double transfer.
5. Every effect carries TIMEOUT. Nothing hangs forever.
6. Every effect has COMPENSATE. Every step can be undone.
7. Fail-closed. If approval, auth, rate-limit, or external call fails, no transfer happens.
8. No raw fetch. Internet only via CALL_EXTERNAL + AUTH + RATE_LIMIT + PUBLIC_ENDPOINT.
9. 95% ENTRALITH / 5% Rust. Business logic lives in ENTRALITH. Rust VM stays frozen.
10. Readable by non-devs. ALL CAPS effects, 2-space indent, one file per workflow.

7 Domains: PEOPLE, FINANCE, OPERATIONS, COMMERCIAL, CUSTOMER, SUPPLY, GOVERNANCE.
7 Workflows: LEAD_TO_CASH, PROCURE_TO_PAY, HIRE_TO_RETIRE, RECORD_TO_REPORT, ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, PLAN_TO_FULFILL.
7 Technical: USAGE_TO_BILLING, SIGNUP_TO_SCALE, CODE_TO_DEPLOY, TRIAL_TO_PAID, KEY_TO_QUOTA, INCIDENT_TO_RESOLUTION, BUILD_TO_CASH.
