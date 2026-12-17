#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
p = Path("crates/cli/src/main.rs")
t = p.read_text()
t = t.replace("        print_usage();\n        return;",
    "        print_usage();\n        return std::process::ExitCode::SUCCESS;")
t = t.replace('            env!("CARGO_PKG_VERSION"));\n        return;',
    '            env!("CARGO_PKG_VERSION"));\n        return std::process::ExitCode::SUCCESS;')
p.write_text(t)
print("exitcode fixed")
PY
cargo test -p entralith-host
cargo run -- --help
cargo run -- --version
./demo_takeover.sh
