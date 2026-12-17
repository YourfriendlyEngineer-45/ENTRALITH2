#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
host_dir = Path("crates/host/src")
lib_p = host_dir / "lib.rs"
lib_t = lib_p.read_text()
lines = [l for l in lib_t.splitlines() if l.strip() != "use crate::Host;"]
lib_t = "\n".join(lines) + "\n"
attrs = [l for l in lib_t.splitlines() if l.strip().startswith("#![")]
rest = [l for l in lib_t.splitlines() if not l.strip().startswith("#![")]
lib_t = "\n".join(attrs + rest) + "\n"
lib_p.write_text(lib_t)
rh_p = host_dir / "real_host.rs"
rh_t = rh_p.read_text()
if rh_t.count("Date") == 1:
    rh_t = rh_t.replace("Date, ", "")
    rh_p.write_text(rh_t)
print("lib + Date fixed")
# collect FakeHost methods
methods = []
seen = set()
for p in host_dir.glob("*.rs"):
    if p.name == "real_host.rs":
        continue
    txt = p.read_text()
    in_impl = False
    depth = 0
    buf = ""
    for line in txt.splitlines():
        s = line.strip()
        if s.startswith("impl FakeHost"):
            in_impl = True
            depth = line.count("{") - line.count("}")
            continue
        if not in_impl:
            continue
        depth += line.count("{") - line.count("}")
        if depth < 0:
            in_impl = False
            continue
        if buf:
            buf += " " + s
            if "{" in s:
                m = re.match(r"pub fn (\w+)\s*\((.*)\)\s*(->\s*[^{]+)?\s*\{", buf)
                if m:
                    nm, ag, rt = m.groups()
                    if "self" in ag and nm not in ("new", "capabilities", "call") and nm not in seen:
                        methods.append((nm, ag.strip(), (rt or "").strip()))
                        seen.add(nm)
                buf = ""
            continue
        if s.startswith("pub fn "):
            buf = s
            if "{" in s:
                m = re.match(r"pub fn (\w+)\s*\((.*)\)\s*(->\s*[^{]+)?\s*\{", buf)
                if m:
                    nm, ag, rt = m.groups()
                    if "self" in ag and nm not in ("new", "capabilities", "call") and nm not in seen:
                        methods.append((nm, ag.strip(), (rt or "").strip()))
                        seen.add(nm)
                buf = ""
print("found methods:", len(methods))
for nm, _, _ in methods:
    print(" ", nm)
Path("/tmp/methods.txt").write_text("\n".join([f"{n}|{a}|{r}" for n, a, r in methods]))
PY
python3 - << 'PY'
from pathlib import Path
import re
host_dir = Path("crates/host/src")
lib_p = host_dir / "lib.rs"
lib_t = lib_p.read_text()
raw = Path("/tmp/methods.txt").read_text().strip().splitlines()
methods = []
for line in raw:
    n, a, r = line.split("|", 2)
    methods.append((n, a, r))
def arg_names(args):
    parts = []
    da = dp = 0
    cur = ""
    for ch in args:
        if ch == "<":
            da += 1
        if ch == ">":
            da -= 1
        if ch == "(":
            dp += 1
        if ch == ")":
            dp -= 1
        if ch == "," and da == 0 and dp == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    out = []
    for part in parts:
        part = part.strip()
        if not part or part in ("&mut self", "&self", "self", "mut self"):
            continue
        if ":" in part:
            nm = part.split(":", 1)[0].strip().replace("mut ", "").strip()
            out.append(nm)
        else:
            out.append(part)
    return ", ".join(out)
# insert into trait Host
trait_lines = []
for n, a, r in methods:
    rp = f" {r}" if r else ""
    trait_lines.append(f"    fn {n}({a}){rp};")
# find trait Host block
lines = lib_t.splitlines()
start = next(i for i, l in enumerate(lines) if "pub trait Host" in l)
depth = 0
end = None
for i in range(start, len(lines)):
    depth += lines[i].count("{") - lines[i].count("}")
    if i > start and depth == 0:
        end = i
        break
if end is not None:
    ins = lines[:end] + trait_lines + lines[end:]
    lib_t = "\n".join(ins) + "\n"
    lib_p.write_text(lib_t)
    print("Host trait extended")
# helper to add fwd impls
def add_fwd(path, target, prefix):
    t = Path(path).read_text()
    needle = f"impl Host for {target}"
    if needle not in t:
        print("no impl Host for", target, "in", path)
        return
    # find that impl block end
    ls = t.splitlines()
    s = next(i for i, l in enumerate(ls) if needle in l)
    d = 0
    e = None
    for i in range(s, len(ls)):
        d += ls[i].count("{") - ls[i].count("}")
        if i > s and d == 0:
            e = i
            break
    if e is None:
        return
    fwd = []
    for n, a, r in methods:
        rp = f" {r}" if r else ""
        an = arg_names(a)
        fwd.append(f"    fn {n}({a}){rp} {{")
        fwd.append(f"        {prefix}.{n}({an})")
        fwd.append("    }")
    new_ls = ls[:e] + fwd + ls[e:]
    Path(path).write_text("\n".join(new_ls) + "\n")
    print("fwd added for", target)
# FakeHost impl is in lib.rs or fake file, search
for p in host_dir.glob("*.rs"):
    if "impl Host for FakeHost" in p.read_text():
        add_fwd(p, "FakeHost", "self")
        break
add_fwd(host_dir / "real_host.rs", "RealHost", "self.inner")
# clean unused FakeHost in gpl/workflow
for name in ["gpl.rs", "workflow.rs"]:
    p = host_dir / name
    t = p.read_text()
    non_use = "\n".join([l for l in t.splitlines() if not l.strip().startswith("use ")])
    if "FakeHost" not in non_use:
        t = t.replace("FakeHost,\n", "")
        t = t.replace("FakeHost,", "")
        t = t.replace(", FakeHost", "")
        t = t.replace("FakeHost", "")
        p.write_text(t)
        print("cleaned", name)
PY
cargo test -p entralith-host
cargo test -p entralith-vm
