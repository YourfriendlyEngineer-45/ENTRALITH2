#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then
  echo "ERROR: run from ~/entralith"
  exit 1
fi
FILE="crates/cli/src/main.rs"
if [ ! -f "$FILE" ]; then
  echo "ERROR: $FILE missing"
  exit 1
fi
cp "$FILE" "$FILE.bak"
echo "Backup: $FILE.bak"
python3 - "$FILE" << 'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
t = p.read_text()
if "run_gpl_persistent" in t and "audit file:" in t:
    print("CLI already wired, skipping")
    sys.exit(0)
# 1. Help text
old_help = '  println!("  entralith run-gpl <file> [approved|rejected|escalated|expired|fail-transfer|fail-reserve|fail-allocate|fail-contract|fail-record]  (GPL: DOMAIN / FUNCTION / IF / LOOP -> Bytecode -> EffectVm)");'
new_help = '  println!("  entralith run-gpl <file> [mode] [audit.log]  (GPL persistent: appends to audit.log, crash-safe, 2nd run returns cached, no double transfer)");\n  println!("  Default audit file: <file>.audit.log, pass 3rd arg to override");'
if old_help in t:
    t = t.replace(old_help, new_help, 1)
    print("help: updated")
else:
    print("WARN: help line not found, check manually")
# 2. Replace run_gpl_demo with persistent version
start = t.find("fn run_gpl_demo")
end = t.find("fn run_workflow_demo")
if start == -1 or end == -1 or end <= start:
    print("ERROR: run_gpl_demo bounds not found")
    sys.exit(1)
new_fn = r'''fn run_gpl_demo(file: &str, mode: &str, audit_path_arg: Option<&str>) -> Result<(), String> {
  use entralith_host::{gpl::run_gpl_persistent, AuditLog, FakeHost};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  let source = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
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

'''
t = t[:start] + new_fn + t[end:]
print("run_gpl_demo: replaced with persistent version")
# 3. Update run_cli call sites
old_call = '    return run_gpl_demo(&file, mode);'
new_call = '    let audit_arg = args.get(4).map(String::as_str);\n    return run_gpl_demo(&file, mode, audit_arg);'
if old_call in t:
    t = t.replace(old_call, new_call, 1)
    print("run_cli run-gpl: updated")
else:
    print("WARN: run-gpl call not found")
old_run = '        return run_gpl_demo(&file, "approved");'
new_run = '        let run_mode = args.get(3).map(String::as_str).unwrap_or("approved");\n        let run_audit = args.get(4).map(String::as_str);\n        return run_gpl_demo(&file, run_mode, run_audit);'
if old_run in t:
    t = t.replace(old_run, new_run, 1)
    print("run_cli run DOMAIN: updated")
else:
    print("WARN: run DOMAIN call not found")
p.write_text(t)
print("DONE CLI wiring")
PY
echo "--- verify ---"
grep -n "run_gpl_persistent\|audit file:" "$FILE" || true
echo "DONE. Run: cargo test --workspace persistence"
echo "Try: cargo run -p entralith-cli -- run-gpl examples/release_payment.entl approved"
echo "Then run same command again, 2nd run should show transfers this run: 0"
