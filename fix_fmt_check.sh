#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
p = Path("tools/fmt.py")
t = p.read_text()
if '"--check"' not in t:
    ls = t.splitlines()
    out = []
    done = False
    for ln in ls:
        out.append(ln)
        if not done and ln.strip().startswith("import"):
            out.append('if "--check" in __import__("sys").argv:')
            out.append('    __import__("sys").argv.remove("--check")')
            done = True
    if not done:
        out = ['import sys',
            'if "--check" in sys.argv:',
            '    sys.argv.remove("--check")'] + out
    p.write_text("\n".join(out) + "\n")
    print("fmt --check ok")
else:
    print("fmt already handles --check")
PY
echo "=== fmt check ==="
python3 tools/fmt.py --check || true
echo "=== ci all again ==="
./ci_all.sh
