#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
# 1. FakeHost inside mod tests
for name in ["gpl.rs", "workflow.rs"]:
    p = Path("crates/host/src") / name
    t = p.read_text()
    if "mod tests" in t and "use crate::FakeHost;" not in t:
        # add after mod tests {
        t = t.replace("mod tests {", "mod tests {\n    use crate::FakeHost;", 1)
        p.write_text(t)
        print("tests import", name)
    elif "use crate::FakeHost;" in t and "mod tests" in t:
        # if top-level still has it, move it: remove top, add in tests
        # top-level is before mod tests
        parts = t.split("mod tests", 1)
        if "FakeHost" in parts[0]:
            parts[0] = parts[0].replace(", FakeHost", "").replace("FakeHost, ", "").replace("FakeHost", "")
            parts[0] = parts[0].replace("{, ", "{").replace(", }", "}").replace(",,", ",")
            if "use crate::FakeHost;" not in parts[1].split("\n", 5)[0:5]:
                t = parts[0] + "mod tests {\n    use crate::FakeHost;" + parts[1][len("mod tests {"):] if False else parts[0] + "mod tests" + parts[1]
                # simpler: just ensure tests has it
                if "use crate::FakeHost;" not in t.split("mod tests", 1)[1][:500]:
                    t = t.replace("mod tests {", "mod tests {\n    use crate::FakeHost;", 1)
            p.write_text(t)
            print("moved", name)
# 2. lib.rs trait docs
p = Path("crates/host/src/lib.rs")
ls = p.read_text().splitlines()
start = next(i for i, l in enumerate(ls) if "pub trait Host" in l)
depth = 0
end = None
for i in range(start, len(ls)):
    depth += ls[i].count("{") - ls[i].count("}")
    if i > start and depth == 0:
        end = i
        break
out = ls[:start]
for i in range(start, (end or len(ls)) + 1):
    ln = ls[i]
    s = ln.strip()
    if s.startswith("fn ") and s.endswith(";"):
        prev = out[-1].strip() if out else ""
        if not prev.startswith("///"):
            nm = s.split("(")[0].replace("fn ", "").strip()
            out.append(f"    /// {nm}.")
    out.append(ln)
out += ls[(end or len(ls)) + 1:]
p.write_text("\n".join(out) + "\n")
print("lib docs ok")
# 3. real_host docs
p = Path("crates/host/src/real_host.rs")
t = p.read_text()
t = t.replace("pub struct RealHost {", "/// RealHost with real systems.\npub struct RealHost {", 1)
t = t.replace("#[must_use]\npub fn value_to_json", "/// Convert Value to JSON.\n#[must_use]\npub fn value_to_json", 1)
for nm, doc in [("seed_decision", "Seed decision."), ("set_fail_transfer", "Set fail transfer."), ("set_fail_external", "Set fail external."), ("set_clock", "Set clock.")]:
    pat = f"    pub fn {nm}("
    if pat in t and f"/// {doc}" not in t:
        t = t.replace(pat, f"    /// {doc}\n{pat}", 1)
for nm, doc in [("transfers", "Transfers."), ("call_count", "Call count.")]:
    pat = f"    #[must_use]\n    pub fn {nm}("
    if pat in t:
        t = t.replace(pat, f"    /// {doc}\n{pat}", 1)
    else:
        pat2 = f"    pub fn {nm}("
        if pat2 in t and f"/// {doc}" not in t:
            t = t.replace(pat2, f"    /// {doc}\n{pat2}", 1)
p.write_text(t)
print("real_host docs ok")
PY
cargo test -p entralith-host
