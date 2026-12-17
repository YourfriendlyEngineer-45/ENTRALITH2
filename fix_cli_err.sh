#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
FILE="crates/cli/src/main.rs"
cp "$FILE" "$FILE.bak2"
python3 - "$FILE" << 'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1]); t = p.read_text()
if "WORKFLOW file, not GPL" in t:
    print("already patched"); sys.exit(0)
old = "  let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;"
new = """  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Workflow {
    return Err("This file is WORKFLOW, not GPL. Use: cargo run -p entralith-cli -- run-file examples/release_payment.entl approved  OR use GPL file: cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved".to_string());
  }
  let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;"""
if old in t:
    t = t.replace(old, new, 1); print("run_gpl_demo: WORKFLOW guard added")
else:
    print("WARN: run_gpl_demo parse line not found")
old2 = "  let def = entralith_parser::parse_workflow(&tokens).map_err(|e| e.to_string())?;"
new2 = """  if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Domain {
    return Err("This file is GPL DOMAIN, not WORKFLOW. Use: cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved".to_string());
  }
  let def = entralith_parser::parse_workflow(&tokens).map_err(|e| e.to_string())?;"""
if old2 in t:
    t = t.replace(old2, new2, 1); print("run_file_demo: DOMAIN guard added")
else:
    print("WARN: run_file_demo parse line not found")
p.write_text(t); print("DONE")
PY
echo "--- verify ---"
grep -n "WORKFLOW file, not GPL\|GPL DOMAIN, not WORKFLOW" "$FILE" || true
