#!/bin/bash
set -e
cd ~/entralith
echo "=== allow found ==="
grep -rn "#\[allow" crates/ --include="*.rs" || true
python3 - << 'PY'
from pathlib import Path
import re
for fp in Path("crates").rglob("*.rs"):
    ls = fp.read_text().splitlines()
    out = []
    changed = False
    for ln in ls:
        nl = re.sub(r"#\!\[allow[^\]]*\]", "", ln)
        nl = re.sub(r"#\[allow[^\]]*\]", "", nl)
        if nl != ln:
            changed = True
            if nl.strip() == "":
                continue
            ln = nl
        out.append(ln)
    if changed:
        fp.write_text("\n".join(out) + "\n")
        print("cleaned", fp)
PY
echo "=== allow removed, real warnings ==="
cargo test -p entralith-host || true
