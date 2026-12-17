#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! CLI: check, compile, run, run-workflow (legacy), run-file (real parser, ALL CAPS).

use std::{env, process::ExitCode};

fn print_help() {
  println!("entralith");
  println!("Usage:");
  println!("  entralith check <file>");
  println!("  entralith compile <file>");
  println!("  entralith run <file> [mode] [audit.log]  (UNIFIED persistent: WORKFLOW or GPL, auto-detect, crash-safe, 2nd run cached)");
  println!("  entralith run-workflow [approved|rejected|fail-transfer]  (legacy hardcoded builder)");
  println!("  entralith run-file <file> [approved|rejected|escalated|expired|fail-transfer|fail-reserve|fail-allocate|fail-contract|fail-record]  (real parser, ALL CAPS)");
  println!("  entralith run-gpl <file> [mode] [audit.log]  (GPL persistent: appends to audit.log, crash-safe, 2nd run returns cached, no double transfer)");
  println!("  Default audit file: <file>.audit.log, pass 3rd arg to override");
  println!("Workflows (7): LEAD_TO_CASH, PROCURE_TO_PAY, HIRE_TO_RETIRE, RECORD_TO_REPORT, ISSUE_TO_RESOLUTION, IDEA_TO_LAUNCH, PLAN_TO_FULFILL");
  println!("Domains (7): PEOPLE, FINANCE, OPERATIONS, COMMERCIAL, CUSTOMER, SUPPLY, GOVERNANCE");
  println!("Examples:");
  println!("  cargo run -p entralith-cli -- run-file examples/release_payment.entl approved");
  println!("  cargo run -p entralith-cli -- run-file examples/workflows/lead_to_cash.entl approved");
  println!("  cargo run -p entralith-cli -- run-file examples/workflows/issue_to_resolution.entl approved");
  println!("  cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl fail-transfer");
  println!("  cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl fail-reserve");
}

fn seed_host_for_mode(
  host: &mut entralith_host::RealHost,
  approval_id: entralith_host::ApprovalId,
  mode: &str,
) {
  use entralith_host::ApprovalDecision;
use entralith_host::Host;
  match mode {
    "rejected" => {
      host.seed_decision(ApprovalDecision::rejected(approval_id, "alice@finance", "amount too high"));
    },
    "escalated" => {
      let mut d = ApprovalDecision::approved(approval_id, "alice@finance");
      d.kind = entralith_host::ApprovalDecisionKind::Escalated;
      host.seed_decision(d);
    },
    "expired" => {
      let mut d = ApprovalDecision::approved(approval_id, "alice@finance");
      d.kind = entralith_host::ApprovalDecisionKind::Expired;
      host.seed_decision(d);
    },
    "fail-transfer" => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
      host.set_fail_transfer(true);
    },
    "fail-reserve" => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
      host.set_fail_reserve(true);
    },
    "fail-allocate" => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
      host.set_fail_allocate(true);
    },
    "fail-contract" => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
      host.set_fail_contract(true);
    },
    "fail-record" => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
      host.set_fail_record(true);
    },
    _ => {
      host.seed_decision(ApprovalDecision::approved(approval_id, "alice@finance"));
    },
  }
}

fn seed_all_approvals(host: &mut entralith_host::RealHost, wf: &entralith_host::Workflow, mode: &str) {
  use entralith_host::workflow::WorkflowStepKind;
  for step in &wf.steps {
    if step.kind == WorkflowStepKind::RequestApproval {
      // host.request_approval builds id as appr-{step_id}-k-demo-{step_id}
      let approval_id = entralith_host::ApprovalId(format!("appr-{}-k-demo-{}", step.id, step.id));
      seed_host_for_mode(host, approval_id, mode);
    }
  }
}

fn print_result(
  wf_id: &str,
  result: &entralith_host::WorkflowResult,
) {
  println!("workflow: {wf_id}");
  println!("outcome: {}", result.outcome);
  println!("transfers: {}", result.transfer_count);
  println!("compensations: {:?}", result.compensations_run);
  println!("audit ({} events):", result.audit.len());
  for ev in &result.audit {
    println!(
      "  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}",
      ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs
    );
  }
}

fn run_file_demo(file: &str, mode: &str, audit_path_arg: Option<&str>) -> Result<(), String> {
  use entralith_host::{AuditLog, RealHost, workflow::{from_ast, run_workflow}};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  use std::collections::BTreeMap;
  let source = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Domain {
    return Err("This file is GPL DOMAIN, not WORKFLOW. Use: cargo run -p entralith-cli -- run examples/gpl/release_payment_gpl.entl approved".to_string());
  }
  let def = entralith_parser::parse_workflow(&tokens).map_err(|e| e.to_string())?;
  println!("parsed WORKFLOW: {} V{}", def.name, def.version);
  println!("steps in AST: {}", def.steps.len());
  let workflow_id = def.name.to_lowercase();
  let wf = from_ast(&def, &workflow_id).map_err(|e| e.to_string())?;
  println!("compiled to host Workflow: {} steps", wf.steps.len());
  for s in &wf.steps {
    println!("  step {} kind={:?} params={:?}", s.id, s.kind, s.params);
  }
  let audit_path = audit_path_arg.map_or_else(|| format!("{file}.audit.log"), |s| s.to_string());
  println!("audit file: {audit_path}");
  let mut log = AuditLog::open(audit_path.clone()).map_err(|e| e.to_string())?;
  let prev: Vec<entralith_vm::effect::AuditEvent> = log.replay().into_iter().filter(|e| e.workflow_id == workflow_id).collect();
  println!("audit before: {} events, {} transfers", prev.len(), log.transfer_count());
  let mut latest: BTreeMap<String, entralith_vm::effect::AuditEvent> = BTreeMap::new();
  for ev in &prev {
    latest.insert(ev.idempotency_key.clone(), ev.clone());
  }
  let all_success = !prev.is_empty() && latest.values().all(|e| e.error_code.is_none());
  if all_success {
    let mut outcome = "completed".to_string();
    for ev in &prev {
      if ev.effect == "await_approval" {
        if let Some(entralith_vm::value::Value::Str(d)) = ev.outputs.get("decision") {
          if d == "rejected" { outcome = "rejected".to_string(); }
          else if d == "escalated" { outcome = "escalated".to_string(); }
          else if d == "expired" { outcome = "expired".to_string(); }
        }
      }
    }
    let comps: Vec<String> = prev.iter().filter(|e| e.effect == "compensate").filter_map(|e| e.outputs.get("compensation")).filter_map(|v| if let entralith_vm::value::Value::Str(s) = v { Some(s.clone()) } else { None }).collect();
    println!("workflow: {workflow_id}");
    println!("outcome: {outcome} (cached, no host call)");
    println!("transfers this run: 0");
    println!("transfers in log: {}", log.transfer_count());
    println!("compensations: {:?}", comps);
    println!("audit ({} events):", prev.len());
    for ev in &prev {
      println!("  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}", ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs);
    }
    println!("audit after: {} events in file, run again for cached result (transfers this run should be 0)", log.replay().len());
    return Ok(());
  }
  let mut host = match RealHost::new("entralith.db", "real_audit.log") {
 Ok(h) => h,
 Err(e) => { eprintln!("RealHost failed: {:?}", e); std::process::exit(1); }
 };
seed_all_approvals(&mut host, &wf, mode);
  let inputs = RuntimeInputs { workflow_id: WorkflowId(workflow_id.clone()), attempt: 1, idempotency_key: "k-demo".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 };
  let result = run_workflow(&wf, &mut host, &inputs);
  let mut appended = 0usize;
  for ev in &result.audit {
    let already = log.cached_outputs(&ev.idempotency_key).is_some() && ev.error_code.is_none();
    if already { continue; }
    if let Err(e) = log.append(ev) { return Err(format!("audit append failed: {}", e.to_string())); }
    appended += 1;
  }
  println!("workflow: {workflow_id}");
  println!("outcome: {}", result.outcome);
  println!("transfers this run: {}", result.transfer_count);
  println!("transfers in log: {}", log.transfer_count());
  println!("compensations: {:?}", result.compensations_run);
  println!("audit ({} events, {} appended this run):", result.audit.len(), appended);
  for ev in &result.audit {
    println!("  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}", ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs);
  }
  println!("audit after: {} events in file, run again for cached result (transfers this run should be 0)", log.replay().len());
  Ok(())
}

fn run_gpl_demo(file: &str, mode: &str, audit_path_arg: Option<&str>) -> Result<(), String> {
  use entralith_host::{gpl::run_gpl_persistent, AuditLog, RealHost};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  let source = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Workflow {
    return Err("This file is WORKFLOW, not GPL. Use: cargo run -p entralith-cli -- run-file examples/release_payment.entl approved  OR use GPL file: cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved".to_string());
  }
  let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;
  println!("parsed GPL: DOMAIN {} with {} functions, {} main stmts", prog.domain, prog.functions.len(), prog.body.len());
  entralith_checker::check_gpl(&prog).map_err(|e| e.to_string())?;
  println!("check: ok");
  let bc = entralith_compiler::compile_gpl(&prog).map_err(|e| e.to_string())?;
  println!("compile: ok, {} instructions, {} constants", bc.instructions.len(), bc.constants.len());
  let workflow_id = prog.domain.to_lowercase();
  let inputs = RuntimeInputs {
    workflow_id: WorkflowId(workflow_id.clone()),
    attempt: 1,
    idempotency_key: "k-demo".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  };
  let audit_path = audit_path_arg.map_or_else(|| format!("{file}.audit.log"), |s| s.to_string());
  println!("audit file: {audit_path}");
  let mut log = AuditLog::open(audit_path.clone()).map_err(|e| e.to_string())?;
  println!("audit before: {} events, {} transfers", log.replay().len(), log.transfer_count());
  let mut host = RealHost::new("data.db", "audit.log").expect("RealHost");
  let result = run_gpl_persistent(&bc, &mut host, &inputs, mode, &mut log);
  println!("gpl: domain={}", prog.domain);
  println!("outcome: {}", result.outcome);
  println!("value: {:?}", result.value);
  println!("transfers this run: {}", result.transfer_count);
  println!("transfers in log: {}", log.transfer_count());
  println!("error: {:?}", result.error_code);
  println!("audit ({} events):", result.audit.len());
  for ev in &result.audit {
    println!(
      "  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}",
      ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs
    );
  }
  println!("audit after: {} events in file, run again for cached result (transfers this run should be 0)", log.replay().len());
  if result.outcome != "completed" {
    return Err(format!("gpl run failed: {:?}", result.error_code));
  }
  Ok(())
}

fn run_workflow_demo(mode: &str) -> Result<(), String> {
  use entralith_host::{ApprovalId, RealHost, workflow::{release_payment_workflow, run_workflow}};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  println!("NOTE: run-workflow uses hardcoded builder (legacy). Use run-file for real parser.");
  let wf = release_payment_workflow("demo-1");
  let mut host = RealHost::new("data.db", "audit.log").expect("RealHost");
  let approval_id = ApprovalId("appr-request-k-demo-request".to_string());
  seed_host_for_mode(&mut host, approval_id.clone(), mode);
  let inputs = RuntimeInputs {
    workflow_id: WorkflowId("demo-1".to_string()),
    attempt: 1,
    idempotency_key: "k-demo".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  };
  let result = run_workflow(&wf, &mut host, &inputs);
  print_result("demo-1", &result);
  let mut host2 = RealHost::new("data.db", "audit.log").expect("RealHost");
  seed_host_for_mode(&mut host2, approval_id, mode);
  let result2 = run_workflow(&wf, &mut host2, &inputs);
  if result.audit == result2.audit {
    println!("replay: identical audit - deterministic");
  } else {
    return Err("replay audit mismatch".to_string());
  }
  Ok(())
}

fn run_cli(args: &[String]) -> Result<(), String> {
  let cmd = args.get(1).map(String::as_str).unwrap_or("");
  if cmd.is_empty() { print_help(); return Ok(()); }
  if cmd == "run-workflow" {
    let mode = args.get(2).map(String::as_str).unwrap_or("approved");
    return run_workflow_demo(mode);
  }
  if cmd == "run-gpl" {
    let file = args.get(2).cloned().ok_or_else(|| "missing file argument for run-gpl".to_string())?;
    let mode = args.get(3).map(String::as_str).unwrap_or("approved");
    let audit = args.get(4).map(String::as_str);
    return run_gpl_demo(&file, mode, audit);
  }
  if cmd == "run-file" {
    let file = args.get(2).cloned().ok_or_else(|| "missing file argument for run-file".to_string())?;
    let mode = args.get(3).map(String::as_str).unwrap_or("approved");
    let audit = args.get(4).map(String::as_str);
    return run_file_demo(&file, mode, audit);
  }
  if cmd == "run" {
    let file = args.get(2).cloned().ok_or_else(|| "missing file argument for run".to_string())?;
    let mode = args.get(3).map(String::as_str).unwrap_or("approved");
    let audit = args.get(4).map(String::as_str);
    let src = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let toks = entralith_lexer::lex(&src).map_err(|e| e.to_string())?;
    if !toks.is_empty() && toks[0] == entralith_lexer::Token::Workflow {
      return run_file_demo(&file, mode, audit);
    }
    if !toks.is_empty() && toks[0] == entralith_lexer::Token::Domain {
      return run_gpl_demo(&file, mode, audit);
    }
    let prog = entralith_parser::parse(&toks).map_err(|e| e.to_string())?;
    entralith_checker::check(&prog).map_err(|e| e.to_string())?;
    let bc = entralith_compiler::compile(&prog).map_err(|e| e.to_string())?;
    let mut vm = entralith_vm::Vm::new(10_000, 64);
    let inputs = entralith_vm::RuntimeInputs { workflow_id: entralith_vm::WorkflowId("cli-run".to_string()), attempt: 1, idempotency_key: "cli-1".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 };
    let out = vm.run(&bc, &inputs).map_err(|e| e.to_string())?;
    println!("run: ok, result = {out}");
    return Ok(());
  }
  let file = args.get(2).cloned().ok_or_else(|| "missing file argument".to_string())?;
  let source = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Workflow {
    let def = entralith_parser::parse_workflow(&tokens).map_err(|e| e.to_string())?;
    match cmd {
      "check" => { println!("check: ok, WORKFLOW {} V{} with {} steps", def.name, def.version, def.steps.len()); Ok(()) },
      "compile" => { let wf = entralith_host::workflow::from_ast(&def, &def.name.to_lowercase()).map_err(|e| e.to_string())?; println!("compile: ok, WORKFLOW {} -> {} host steps", def.name, wf.steps.len()); Ok(()) },
      _ => Err(format!("unknown command: {cmd}")),
    }
  } else if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Domain {
    let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;
    match cmd {
      "check" => { entralith_checker::check_gpl(&prog).map_err(|e| e.to_string())?; println!("check: ok, GPL DOMAIN {} with {} functions", prog.domain, prog.functions.len()); Ok(()) },
      "compile" => { let bc = entralith_compiler::compile_gpl(&prog).map_err(|e| e.to_string())?; println!("compile: ok, GPL DOMAIN {} -> {} instructions", prog.domain, bc.instructions.len()); Ok(()) },
      _ => Err(format!("unknown command: {cmd}")),
    }
  } else {
    let program = entralith_parser::parse(&tokens).map_err(|e| e.to_string())?;
    match cmd {
      "check" => { entralith_checker::check(&program).map_err(|e| e.to_string())?; println!("check: ok"); Ok(()) },
      "compile" => { let bc = entralith_compiler::compile(&program).map_err(|e| e.to_string())?; println!("compile: ok, {} instructions", bc.instructions.len()); Ok(()) },
      _ => Err(format!("unknown command: {cmd}")),
    }
  }
}

fn print_usage() {
    println!("Usage:");
    println!("  entralith --help");
    println!("  entralith --version");
    println!("  entralith run <file.entl>");
}
fn main() -> ExitCode {
  let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help"
        || a == "-h") {
        print_usage();
        return std::process::ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--version"
        || a == "-V") {
        println!("entralith {}",
            env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::SUCCESS;
    }
  match run_cli(&args) {
    Ok(()) => ExitCode::SUCCESS,
    Err(msg) => {
      eprintln!("error: {msg}");
      ExitCode::FAILURE
    },
  }
}
