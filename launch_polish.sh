#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
# 1. CLI --help and --version
p = Path("crates/cli/src/main.rs")
t = p.read_text()
if "fn print_usage" not in t:
    u = 'fn print_usage() {\n'
    u += '    println!("Usage:");\n'
    u += '    println!("  entralith --help");\n'
    u += '    println!("  entralith --version");\n'
    u += '    println!("  entralith run <file.entl>");\n'
    u += '}\n'
    t = t.replace("fn main", u + "fn main", 1)
if 'any(|a| a == "--help"' not in t:
    ls = t.splitlines()
    out = []
    done = False
    head = t.split("fn main", 1)[1].split("{", 1)[0]
    ret = "return Ok(());" if "Result" in head else "return;"
    for ln in ls:
        out.append(ln)
        if not done and ln.strip().startswith("let args"):
            if ";" in ln:
                out.append('    if args.iter().any(|a| a == "--help"')
                out.append('        || a == "-h") {')
                out.append("        print_usage();")
                out.append(f"        {ret}")
                out.append("    }")
                out.append('    if args.iter().any(|a| a == "--version"')
                out.append('        || a == "-V") {')
                out.append('        println!("entralith {}",')
                out.append('            env!("CARGO_PKG_VERSION"));')
                out.append(f"        {ret}")
                out.append("    }")
                done = True
    if not done:
        # no let args, add after fn main {
        out = []
        for ln in ls:
            out.append(ln)
            if not done and ln.strip().startswith("fn main"):
                if "{" in ln:
                    out.append("    let args: Vec<String> =")
                    out.append("        std::env::args().collect();")
                    out.append('    if args.iter().any(|a| a == "--help"')
                    out.append('        || a == "-h") {')
                    out.append("        print_usage();")
                    out.append(f"        {ret}")
                    out.append("    }")
                    done = True
    t = "\n".join(out) + "\n"
p.write_text(t)
print("cli help/version ok")
# 2. CHANGELOG
ver = "0.1.0"
for fp in [Path("Cargo.toml"), Path("crates/cli/Cargo.toml")]:
    if fp.exists():
        m = re.search(r'version\s*=\s*"([^"]+)"', fp.read_text())
        if m:
            ver = m.group(1)
            break
cp = Path("CHANGELOG.md")
if not cp.exists():
    s = "# Changelog\n\n"
    s += f"## [{ver}] - 2026-12-17\n\n"
    s += "### Added\n"
    s += "- RealHost wired into CLI, no more FakeHost.\n"
    s += "- USAGE_TO_BILLING takeover demo on RealHost.\n"
    s += "- Double run equals no double charge.\n"
    s += "- Stone Ledger seal and verify, tamper equals caught.\n"
    s += "- CLI --help and --version from Cargo.toml.\n"
    cp.write_text(s)
    print("CHANGELOG ok", ver)
else:
    print("CHANGELOG exists")
PY
cat > demo_takeover.sh << 'DEMOEOF'
#!/bin/bash
set -e
cd ~/entralith
D=demo_takeover
rm -rf $D
mkdir -p $D
cp examples/gpl/technical/usage_to_billing.entl $D/
cd $D
echo "=== run 1, should be 1 ==="
cargo run --manifest-path ../Cargo.toml -- run usage_to_billing.entl
echo "=== run 2, should be 0 ==="
cargo run --manifest-path ../Cargo.toml -- run usage_to_billing.entl
echo "=== seal ==="
python3 ../tools/stone_ledger.py seal usage_to_billing.entl.audit.log
echo "=== tamper ==="
cp usage_to_billing.entl.audit.log usage_to_billing.entl.audit.log.bak
sed -i 's/transferred/tampered/' usage_to_billing.entl.audit.log
python3 ../tools/stone_ledger.py verify usage_to_billing.entl.audit.log || true
echo "=== restore ==="
cp usage_to_billing.entl.audit.log.bak usage_to_billing.entl.audit.log
python3 ../tools/stone_ledger.py verify usage_to_billing.entl.audit.log
DEMOEOF
chmod +x demo_takeover.sh
cargo test -p entralith-host
echo "=== help ==="
cargo run -- --help
echo "=== version ==="
cargo run -- --version
echo "=== demo ==="
./demo_takeover.sh
