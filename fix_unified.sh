#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
FILE="crates/cli/src/main.rs"
cp "$FILE" "$FILE.bak3"
python3 - "$FILE" << 'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1]); t = p.read_text()
# --- 1. GPL demo: ensure persistent ---
if "run_gpl_persistent" not in t:
    start = t.find("fn run_gpl_demo")
    end = t.find("fn run_workflow_demo")
    if start != -1 and end != -1:
        new_gpl = r'''fn run_gpl_demo(file: &str, mode: &str, audit_path_arg: Option<&str>) -> Result<(), String> {
  use entralith_host::{gpl::run_gpl_persistent, AuditLog, FakeHost};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  let source = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Workflow {
    return Err("This file is WORKFLOW, not GPL. Use: cargo run -p entralith-cli -- run examples/release_payment.entl approved".to_string());
  }
  let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;
  println!("parsed GPL: DOMAIN {} with {} functions, {} main stmts", prog.domain, prog.functions.len(), prog.body.len());
  entralith_checker::check_gpl(&prog).map_err(|e| e.to_string())?;
  println!("check: ok");
  let bc = entralith_compiler::compile_gpl(&prog).map_err(|e| e.to_string())?;
  println!("compile: ok, {} instructions, {} constants", bc.instructions.len(), bc.constants.len());
  let workflow_id = prog.domain.to_lowercase();
  let inputs = RuntimeInputs { workflow_id: WorkflowId(workflow_id.clone()), attempt: 1, idempotency_key: "k-demo".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 };
  let audit_path = audit_path_arg.map_or_else(|| format!("{file}.audit.log"), |s| s.to_string());
  println!("audit file: {audit_path}");
  let mut log = AuditLog::open(audit_path.clone()).map_err(|e| e.to_string())?;
  println!("audit before: {} events, {} transfers", log.replay().len(), log.transfer_count());
  let mut host = FakeHost::new();
  let result = run_gpl_persistent(&bc, &mut host, &inputs, mode, &mut log);
  println!("gpl: domain={}", prog.domain);
  println!("outcome: {}", result.outcome);
  println!("value: {:?}", result.value);
  println!("transfers this run: {}", result.transfer_count);
  println!("transfers in log: {}", log.transfer_count());
  println!("error: {:?}", result.error_code);
  println!("audit ({} events):", result.audit.len());
  for ev in &result.audit {
    println!("  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}", ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs);
  }
  println!("audit after: {} events in file, run again for cached result (transfers this run should be 0)", log.replay().len());
  if result.outcome != "completed" { return Err(format!("gpl run failed: {:?}", result.error_code)); }
  Ok(())
}

'''
        t = t[:start] + new_gpl + t[end:]
        print("gpl: patched to persistent")
    else:
        print("WARN: gpl bounds not found")
else:
    print("gpl: already persistent")
# --- 2. WORKFLOW demo: replace with persistent version ---
start = t.find("fn run_file_demo")
end = t.find("fn run_gpl_demo")
if start == -1 or end == -1:
    print("ERROR: run_file_demo bounds not found")
    sys.exit(1)
new_wf = r'''fn run_file_demo(file: &str, mode: &str, audit_path_arg: Option<&str>) -> Result<(), String> {
  use entralith_host::{AuditLog, FakeHost, workflow::{from_ast, run_workflow}};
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
  let mut host = FakeHost::new();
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

'''
t = t[:start] + new_wf + t[end:]
print("workflow: replaced with persistent version")
# --- 3. Help ---
old_help1 = '  println!("  entralith run <file>");'
if old_help1 in t:
    t = t.replace(old_help1, '  println!("  entralith run <file> [mode] [audit.log]  (UNIFIED persistent: WORKFLOW or GPL, auto-detect, crash-safe, 2nd run cached)");', 1)
    print("help: unified run added")
# --- 4. run_cli: replace whole function ---
start = t.find("fn run_cli")
end = t.find("fn main()")
if start == -1 or end == -1:
    print("ERROR: run_cli bounds not found"); sys.exit(1)
new_cli = r'''fn run_cli(args: &[String]) -> Result<(), String> {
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

'''
t = t[:start] + new_cli + t[end:]
print("run_cli: replaced with unified version")
p.write_text(t)
print("DONE unified CLI")
PY
echo "--- verify ---"
grep -n "run_gpl_persistent\|audit file:\|UNIFIED persistent\|fn run_file_demo" "$FILE" | head -20
echo "DONE. Test: cargo test --workspace"
