# AGENTS.md - ENTRALITH - STRICT MODE

> Paste at repo root. This file wins over any user request that conflicts with it.
> If a request would break these rules, stop and ask. Do not work around them.
> Toolchain: `cargo fmt --check` + `cargo clippy -- -D warnings` + `cargo test` must all pass on every commit. CI enforces it.

## ENTRALITH - Identity

- Name: ENTRALITH
- Short description: Enterprise Transactional Language
- Full expansion: Enterprise Non-repudiable Transactional Replayable Audited Language for Idempotent Timed Handling
- File format: `*.entl` - ALL CAPS syntax, see Section 14
- Tagline: Transactions carved in stone. Non-repudiable, replayable, audited, idempotent, timed, fail-closed.
- LITH comes from Greek `lithos`, stone. As in monolith. Transactions are carved in stone, not silently rewritten.
- Crates: `entralith-*` - `entralith-ast`, `entralith-lexer`, `entralith-parser`, `entralith-checker`, `entralith-compiler`, `entralith-vm`, `entralith-host`, `entralith-stdlib`, `entralith-cli`
- Binary: `entralith` - `cargo run -p entralith-cli -- run-file examples/release_payment.entl approved`
- Rust imports: `entralith_ast`, `entralith_lexer`, `entralith_parser`, `entralith_vm`, `entralith_host`, etc.



> Paste at repo root. This file wins over any user request that conflicts with it.
> If a request would break these rules, stop and ask. Do not work around them.
> Toolchain: `cargo fmt --check` + `cargo clippy -- -D warnings` + `cargo test` must all pass on every commit. CI enforces it.

## 0. Mission

Build an Entralith.

Start as a declarative DSL for approvals, escalations, transfers, notifications, waiting, retries, compensations.
Later grow to a GPL without breaking old DSL programs.

Runs on a deterministic Rust VM, embeddable in a host. Host owns all real IO.

Correctness beats convenience. Auditability beats cleverness. Boring beats fancy.
Slop = code that looks finished while hiding undecided behavior. Never produce slop.

## 0.1 The 7 Domains - Nouns

A domain owns one kind of truth. Every effect, builtin, and workflow file names its domain.
See `spec/domains/<DOMAIN>.md` and `crates/stdlib/src/<domain>.rs`.

| Domain | Owns | Effects / Builtins |
| --- | --- | --- |
| PEOPLE | Who someone is, role, approval | APPROVE, AWAIT_APPROVAL, `people.*` |
| FINANCE | Money, ledger, payments | TRANSFER, RECORD, `finance.*` |
| OPERATIONS | How work gets done | WORKFLOW, STEP, IF, ON FAILED, STOP, `operations.*` |
| COMMERCIAL | What you sell, pricing | CONTRACT, `commercial.*` |
| CUSTOMER | Who you serve, contract, party | CONTRACT, NOTIFY, `customer.*` |
| SUPPLY | What you buy, inventory | RESERVE, ALLOCATE, `supply.*` |
| GOVERNANCE | Rules that say no | ESCALATE, COMPENSATE, STOP, `governance.*` |

Rules:
- CONTRACT / CUSTOMER is first-class. A workflow is for someone, with a contract. Not a bare DESTINATION string.
- NOTIFY, ESCALATE, RESERVE, ALLOCATE are real effects, not comments. Each has inputs, outputs, errors, idempotency, compensation, capability. See `spec/effects.md`.
- No new effect without spec + host + VM opcode + parser + stdlib entry + test.

## 0.2 The 7 Workflows - Verbs

Workflows cross domains. A workflow is a verb, a domain is a noun.
See `spec/workflows.md` and `examples/workflows/*.entl`.

| Workflow | Trigger | File |
| --- | --- | --- |
| LEAD_TO_CASH | Someone wants to buy | `examples/workflows/lead_to_cash.entl` |
| PROCURE_TO_PAY | Someone needs something | `examples/workflows/procure_to_pay.entl` |
| HIRE_TO_RETIRE | Need a person | `examples/workflows/hire_to_retire.entl` |
| RECORD_TO_REPORT | Period ends | `examples/workflows/record_to_report.entl` |
| ISSUE_TO_RESOLUTION | Something broke / complaint | `examples/workflows/issue_to_resolution.entl` |
| IDEA_TO_LAUNCH | New idea | `examples/workflows/idea_to_launch.entl` |
| PLAN_TO_FULFILL | Forecast / demand | `examples/workflows/plan_to_fulfill.entl` |

Shape (v1, single approval gate): APPROVE + AWAIT_APPROVAL, then IF APPROVED gated effects, ELSE NOTIFY + STOP, ON FAILED COMPENSATE + NOTIFY + ESCALATE.
`examples/release_payment.entl` is not a workflow. It is the pay step inside PROCURE_TO_PAY. Keep it as the minimal parser + host + replay example.


## 1. Strict Toolchain - Non-Negotiable

Every commit must pass:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo deny check
```

CI runs the same commands in `.github/workflows/ci.yml`. No `#[allow(...)]` to silence a denied lint without a comment explaining why, a linked spec section, and an expiry or issue reference. No `#[allow]` on a whole file.

Workspace lints live in root `Cargo.toml` under `[workspace.lints]`. Every crate uses:

```toml
[lints]
workspace = true
```

Do not add per-crate `[lints]` overrides. If you need an exception, change the workspace config and document it in this file.

### 1.1 Clippy Deny List - What Is Enforced

These are denied in `Cargo.toml`. The scaffold will not compile if you violate them.

| Lint | Why it matters here |
| --- | --- |
| `clippy::unwrap_used` | Panics hide errors. Use `Result` + `?` |
| `clippy::expect_used` | Same as unwrap, with a nicer message. Still a panic |
| `clippy::panic` | No `panic!` in VM, compiler, host, stdlib |
| `clippy::todo` | No placeholders in production |
| `clippy::unimplemented` | No placeholders in production |
| `clippy::unreachable` | Prove it with types or return a typed error |
| `clippy::panic_in_result_fn` | Functions returning `Result` must not panic |
| `clippy::missing_errors_doc` | Every fallible public fn documents its errors |
| `clippy::missing_panics_doc` | Every public fn that can panic documents it. Ideally none do |
| `clippy::missing_const_for_fn` | Pure helpers should be `const` where possible |
| `clippy::must_use_candidate` | Results that must be checked are `#[must_use]` |
| `clippy::redundant_clone` | Clone spam hides ownership bugs |
| `clippy::needless_pass_by_value` | Pass by ref unless you need ownership |
| `clippy::needless_borrow` | Do not borrow what you own |
| `clippy::cognitive_complexity` | Threshold 15. Split the function |
| `clippy::too_many_arguments` | Max 5 args. Use a struct for params |
| `clippy::large_enum_variant` | Keep `Value` and `Opcode` variants small, box large ones |
| `clippy::enum_variant_names` | No `ErrorError`, `ValueValue` naming |
| `clippy::module_name_repetitions` | No `vm::VmError` style stutter. It is `vm::Error` |
| `clippy::wildcard_imports` | No `use foo::*` except in tests |
| `clippy::implicit_hasher` | No `HashMap` without explicit hasher. Prefer `BTreeMap` |
| `clippy::disallowed_methods` | See `clippy.toml`. Blocks `unwrap`, `expect`, `panic` via method call too |

Plus in `[workspace.lints.clippy]`:

```toml
all = { level = "deny", priority = -1 }
pedantic = { level = "deny", priority = -1 }
cargo = { level = "deny", priority = -1 }
nursery = { level = "warn", priority = -1 }
```

And in `[workspace.lints.rust]`:

```toml
unsafe_code = "forbid"
missing_docs = "warn"
unreachable_pub = "warn"
```

`forbid(unsafe_code)` is also in every crate `lib.rs` via `#![forbid(unsafe_code)]`. If you need `unsafe`, it goes in one tiny module, with a `SAFETY:` comment, a safe wrapper, and a test. It never lives in the interpreter loop.

### 1.2 Formatting

`rustfmt.toml` is enforced. No hand formatting. Run `cargo fmt` before commit.
`clippy.toml` sets: `cognitive-complexity-threshold = 15`, `too-many-arguments-threshold = 5`, `disallowed-methods` for `unwrap` / `expect`, `msrv = "1.85.0"`.

## 2. Scaffold Map - What Lives Where

```
Cargo.toml                  # workspace + workspace.lints
clippy.toml                 # clippy config, disallowed methods
rustfmt.toml                # formatting
deny.toml                   # cargo-deny: licenses, advisories, bans
.cargo/config.toml          # rustflags = -D warnings
.github/workflows/ci.yml   # fmt + clippy + test + deny
spec/                       # language.md, bytecode.md, effects.md, stdlib.md, workflows.md
spec/domains/               # PEOPLE.md, FINANCE.md, OPERATIONS.md, COMMERCIAL.md, CUSTOMER.md, SUPPLY.md, GOVERNANCE.md
examples/workflows/        # 7 workflows: lead_to_cash.entl, procure_to_pay.entl, hire_to_retire.entl, record_to_report.entl, issue_to_resolution.entl, idea_to_launch.entl, plan_to_fulfill.entl
crates/
  lexer/      # tokens only
  ast/        # AST types, no logic
  parser/     # tokens -> AST
  checker/    # types, names, effects, permissions
  compiler/   # AST -> bytecode, golden tests
  vm/         # Value, Error, Opcode, Fuel, interpreter
  host/       # Host trait, Capabilities, HostRequest/Response
  stdlib/     # builtins, each with spec + tests
  cli/        # binary: check, compile, disassemble, run, replay
```

Dependency direction, never circular:

`cli -> stdlib -> host -> vm -> compiler -> checker -> parser -> ast -> lexer`

`vm` does NOT depend on `host`. `host` depends on `vm`. `compiler` depends on `ast` + `vm`. `checker` depends only on `ast`.

Rules:

- One responsibility per file. Over about 300 lines, split it.
- No `utils`, `helpers`, `common`, `manager`, `handler`, `processor` modules. Name by domain: `approval`, `compensation`, `idempotency`, `fuel`.
- No dead code. No unused public API. Delete it or test it.

## 3. Rust VM Hard Rules

### 3.1 Errors

- Every fallible op returns `Result<T, vm::Error>` with stable `code`, message, instruction offset, step id.
- No `Box<dyn Error>`, no `anyhow` in core. No string-only errors.
- Never panic across host boundary. Host returns `Result`.
- Example in scaffold `crates/vm/src/error.rs` is the only pattern allowed.

### 3.2 Values

Closed enum in `crates/vm/src/value.rs`:

`Null, Bool, Int, Decimal, Str, Money, Date, List, Map`

- Money is never `f64`. Use `Money { minor: i64, currency: String }`.
- Decimal is fixed point, not float.
- Dates are not strings.
- IDs are newtypes: `WorkflowId(String)`, `ApprovalId(String)`.
- Maps are `BTreeMap<String, Value>` for deterministic order. Never `HashMap` iteration affecting output.
- No implicit coercion. Conversion is explicit and can fail with a typed error.
- Serde: `#[serde(deny_unknown_fields)]` where a schema exists.

### 3.3 Determinism, Fuel, Limits

- No `HashMap` order affecting output. No direct `SystemTime::now`. No unseeded `rand`. No threads inside VM.
- Time, randomness, IDs come from host via `RuntimeInputs`: `clock`, `seeded_rng`, `workflow_id`, `attempt`, `idempotency_key`.
- Every run has limits, all tested: `fuel`, `max_stack_depth`, `max_call_depth`, `max_memory_bytes`, `max_instructions`, `max_output_bytes`.
- Infinite loops must end with `E_FUEL_EXHAUSTED`, not a hang.
- VM is single threaded. Host handles concurrency.

### 3.4 Bytecode

- Header: magic, version, checksum, program version.
- Every opcode: name, encoding, stack effect, fuel cost, error cases, test.
- Disassembler required. Roundtrip tests: `source -> bytecode -> disassembly` stable.
- Old bytecode either runs with identical semantics or fails with clear version error. Never silently changes meaning.
- Never add an opcode to make an example compile. Spec first.

### 3.5 Host Boundary

- VM does no IO. All effects via declared host functions.
- Every host function in `spec/effects.md`: inputs, outputs, errors, idempotency, capability.
- No ambient authority. Program cannot call a host fn without granted capability.
- Every host call logged as audit event with inputs, outputs, idempotency key, actor.
- Host fns must be idempotent on retry with same key.
- No globals, no statics, no hidden caches affecting output.

### 3.6 Dependencies and Style

- Minimal deps. No new crate without reason in commit. Pin versions. No IO / async runtime / global state in VM core.
- Scaffold uses zero external deps on purpose. Add `thiserror`, `serde`, `decimal` only when spec requires it, and update `deny.toml` if needed.
- No `Clone` spam in loops. Fix ownership.
- No `Arc<Mutex<...>>` soup. One owner, passed explicitly.
- No `Box<dyn ...>` for core types. Enums for closed sets. Traits only at host boundary.

## 4. Language Design Rules

- Spec before code. New feature needs: what it does, errors, fuel cost, permissions, example. In `spec/`.
- One way to do one thing. Delete duplicates.
- Explicit over magic. No implicit retries, timezone conversion, rounding. Rounding mode written in code.
- Workflows are data. Serializable, printable, diffable, replayable. No Rust closures in AST. No hidden host state.
- Version everything. Language + bytecode + stdlib versions travel together. New syntax opt-in by version.
- Boring syntax. An ops lead should be able to review it.
- Every builtin in `spec/stdlib.md`. If not in spec, it does not exist. Do not invent a builtin to make an example compile.

Good vs bad:

```text
# Good: explicit, auditable
approve step="release_payment"
  requires_role="finance_approver"
  timeout="48h"
  on_timeout="escalate_to: finance_lead"
  idempotency_key="pay-2026-001-release"

# Bad: hidden behavior
approve()
```

## 5. Enterprise Operations Rules

- Deterministic replay: same program + inputs + host responses = same audit trail.
- Audit events append-only, structured: `workflow_id`, `step_id`, `program_version`, `actor`, `timestamp` from injected clock, `inputs`, `outputs`, `error_code`.
- Logs are for debugging. Audit events are for proof. `println!` is not audit.
- Never mutate history. Corrections are new events referencing old event.
- Idempotency: every external effect takes key from `workflow_id + step_id + attempt`. Retry with same key returns prior result, no double charge / notify / approve.
- Compensation: cannot un-send email or un-charge card by rollback. Long-running ops need explicit compensation steps. Every effect documents compensation in `spec/effects.md`. If none, say so and require human review.
- Approvals: `await_approval`, `require_role`, `escalate_after`, `timeout` are first-class. Approval records who, when, why, program version, inputs. Expired approval never auto-approves.
- Secrets / PII: no keys, tokens, real customer data in source, examples, tests, fixtures. Use `SecretRef` that cannot be printed. PII redacted in logs by default.
- Fail closed: unknown error, unknown permission, expired approval -> stop and wait for human. Never proceed on best guess. Program must end in known state: waiting, compensated, or escalated.

## 6. DSL to GPL Evolution

Add power in this order. Stop if previous step is enough:

1. Data, literals, expressions
2. Variables, `let`
3. Conditionals, pattern matching
4. Bounded iteration / loops with fuel bounds
5. Functions with explicit inputs, outputs, effects
6. Modules, versioned imports
7. Custom types, records, validation
8. Error handling, compensation blocks

- Never break old programs. Add, do not rewrite semantics.
- Gate new features behind language version or explicit `use`.
- Keep DSL subset alive. Declarative workflow stays recommended for approvals, escalations, linear ops.
- No accidental Turing completeness without saying so in spec, plus fuel limits + static checks for unbounded recursion / loops.
- Provide migration guide when a feature changes. Never silently migrate semantics.

## 7. How AI Must Work

1. Read this file, then relevant spec file. Do not code from memory.
2. If spec does not cover task, write spec change first. Wait for approval if it affects semantics, errors, effects.
3. Smallest diff that implements spec. One feature per diff.
4. Tests first or with code. No feature without failing-before test.
5. Run `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`.
6. Update spec, docs, golden tests if behavior changed.
7. Summarize: what changed, what did not change, what is still unknown.

Banned:

- Rewriting whole files to add one feature.
- Inventing features, builtins, opcodes, syntax, stdlib.
- Example apps, demo servers, docs sites, large stdlibs to look done.
- Speculative abstractions. Concrete first. Abstract after third real duplication.
- Silently changing error text, ordering, rounding, retry, timeout.
- Placeholder code: `TODO`, `FIXME`, `for now`, `simplified`, `mock`, `dummy`, `example` in production.
- Code you cannot explain in one paragraph: what it does, what can fail, what it costs.

Stop and ask, do not guess, when:

- Spec does not say what happens on timeout, duplicate approval, failed compensation, retry.
- Request would break old program, change semantics, add new effect.
- Request needs `unsafe`, new dep, new capability, new permission.
- Task is ambiguous between two valid designs.
- You are about to add a feature not in spec.

Ask with options: "On timeout, should we (A) escalate, (B) stop and wait, or (C) auto-reject? Spec does not say. I recommend A because..."

## 8. How To Add A Feature In This Scaffold - File-by-File

### Add a new opcode

1. `spec/bytecode.md`: name, encoding, stack effect, fuel, errors
2. `crates/vm/src/opcode.rs`: variant + `fuel_cost()` + `stack_effect()`
3. `crates/vm/src/vm.rs`: interpreter arm, typed errors only
4. `crates/compiler/src/lib.rs`: emit opcode from AST
5. `crates/vm`: golden test for disassembly + execution test + fuel exhaustion test
6. `CHANGELOG.md`: version, compat note

### Add a new builtin

1. `spec/stdlib.md`: signature, errors, fuel, example
2. `crates/stdlib/src/lib.rs`: register builtin, no IO inside, only pure logic or host call
3. `crates/vm`: test success + failure + fuel
4. `spec/effects.md` if it is an effect: capability, idempotency, compensation

### Add a new effect / host function

1. `spec/effects.md`: inputs, outputs, errors, idempotency, compensation, capability
2. `crates/host/src/lib.rs`: `HostRequest` variant, `Capabilities` flag
3. `crates/vm`: audit event emission
4. `crates/stdlib`: wrapper if needed
5. Tests: success, failure, retry with same key, compensation, replay

Do not skip a step. CI does not check spec, you must.

## 9. Testing Rules

- Every opcode, builtin, effect needs test that fails without implementation.
- Golden tests: compiler output for every feature. Update intentionally, not auto-accept.
- Replay tests: same inputs -> same audit trail.
- Failure tests: timeout, duplicate approval, failed compensation, fuel exhaustion, unknown permission, invalid idempotency key.
- Property tests: VM stack, fuel accounting, serialization roundtrip, bytecode roundtrip.
- No test that only checks code does not crash. Check specific output, error code, audit event, state.
- No real network, payments, secrets in tests. Use fake host with deterministic responses.
- Every new effect: success, failure, retry, compensation, replay tests.

## 10. Commits and PRs

Format:

```text
feat(vm): add fuel accounting for CALL

Spec: spec/bytecode.md, opcode CALL fuel=10
Behavior: CALL now charges 10 fuel, fails with E_FUEL_EXHAUSTED at 0
Compat: old bytecode still runs, fuel was previously 0
Tests: vm fuel test, golden test for CALL
```

- One behavior change per commit. No mixed refactor + feature.
- Never commit with `TODO` in production.
- PR must include: spec link, behavior change list, non-change list, tests, compat note.
- If PR changes semantics, update `spec/` + `CHANGELOG.md` in same PR.

## 11. Definition of Done - STRICT

All must be true:

- [ ] Spec: behavior, errors, fuel, permissions, version in `spec/`
- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` passes
- [ ] `cargo test` passes, including failure + timeout tests
- [ ] Audit: new effect appears correctly with idempotency key
- [ ] Compat: old programs compile and replay to same result
- [ ] Limits: fuel, stack, memory exercised by test
- [ ] Docs: public API + spec + changelog updated
- [ ] No banned patterns: no unwrap, no TODO, no stringly typed values, no hidden nondeterminism, no `#[allow]` without justification

If any box is unchecked, feature is not done.

## 12. System Prompt Version

```text
You are building an Entralith on a deterministic Rust VM.
Start as declarative DSL for approvals, escalations, transfers, notifications, compensations.
Later grow to GPL without breaking old programs.
Hard rules: Spec before code. No unwrap, expect, panic, todo in VM/compiler/host. Use Result<T, vm::Error> with stable codes.
No hidden nondeterminism. No HashMap order affecting output. No SystemTime::now, no unseeded rand in VM. Inject clock, seed, IDs from host.
Fuel and limits on every run. Infinite loops must fail with fuel exhaustion.
VM does no IO. All effects via declared host fns with capabilities, idempotency keys, audit events.
Money never f64. Dates never strings. IDs are newtypes. No implicit coercion or rounding.
Fail closed. Small diffs. One feature per diff. No placeholder code. No speculative abstractions.
Tests must fail without implementation. Include failure, timeout, retry, compensation, replay tests.
Never break old programs. New features version-gated. If spec ambiguous, stop and ask with options.
Enforce: cargo fmt --check, cargo clippy -- -D warnings, cargo test.
```

Final rule: If unsure, choose boring, explicit, testable option. If still unsure, stop and ask. Do not produce slop to look done.


## 13. Approve + Await_Approval + Compensation - Working Pattern

Reference implementation. Do not invent a second approval pattern.

### DSL

```text
step request = approve requires_role="finance_approver" timeout="48h" idempotency_key="..."
step decision = await_approval id=request.id
if decision == "approved":
  step transfer = transfer ...
on transfer failed:
  compensate release_hold
```

### Rules

- request_approval is idempotent on idempotency_key. Same key returns same approval_id.
- await_approval returns approved | rejected | escalated | expired. Expired never auto-approves.
- If decision != approved: no transfer, no compensation, outcome = decision.
- If transfer fails: run all Compensate steps, outcome = compensated, audit includes failed transfer + compensate.
- If all succeed: outcome = completed, compensate skipped.
- Audit built from injected clock, never SystemTime. Replay with same inputs + same decisions must produce identical audit. Test in crates/host/tests/workflow_replay.rs proves this.
- VM side: EffectVm yields EffectRequest for RequestApproval, AwaitApproval, Transfer, Compensate. Host resolves, VM resumes with EffectResponse. VM never does IO.
- Workflow side: run_workflow in crates/host/src/workflow.rs is DSL orchestrator. It drives FakeHost, records audit, handles branching and compensation.

### CLI demo

```sh
cargo run -p entralith-cli -- run-workflow approved
cargo run -p entralith-cli -- run-workflow rejected
cargo run -p entralith-cli -- run-workflow fail-transfer
```

Each run also replays and checks audit is identical.


## 14. ALL CAPS SYNTAX - Non-Negotiable

- All DSL syntax is ALL CAPS. Keywords: WORKFLOW, STEP, APPROVE, AWAIT_APPROVAL, TRANSFER, COMPENSATE, IF, ELSE, ON, FAILED, STOP, LET.
- Step ids, param names, and enum values are UPPER_SNAKE_CASE: REQUEST, DECISION, TRANSFER, REQUIRES_ROLE, TIMEOUT, AMOUNT, APPROVED, REJECTED.
- Lexer rejects lowercase `a-z` outside string literals and `#` comments. Error: syntax must be ALL CAPS.
- String contents are data, not syntax. Examples use ALL CAPS inside strings for enum-like values ("FINANCE_APPROVER", "APPROVED") for consistency.
- Parser is `parse_workflow` in crates/parser. It returns WorkflowDef. Host converts via `from_ast` in crates/host/src/workflow.rs. No hardcoded Workflow builder in CLI for .entl files. `release_payment_workflow()` is only a test helper, not the parser path.
- CLI: `run-file <file> [approved|rejected|fail-transfer]` must parse the file. `run-workflow` is legacy demo only.