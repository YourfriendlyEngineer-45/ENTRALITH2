#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
# real_host: add Approval*, drop Date
p = Path("crates/host/src/real_host.rs")
t = p.read_text()
ls = t.splitlines()
out = []
for ln in ls:
    s = ln.strip()
    if s.startswith("use crate::{") and "ApprovalDecision" not in s:
        ln = ln.replace("use crate::{", "use crate::{ApprovalDecision, ApprovalId, ApprovalRequest, ", 1)
    if s.startswith("use entralith_vm") and "Date" in s:
        ln = ln.replace("Date, ", "").replace(", Date", "").replace("Date", "")
        ln = ln.replace("{, ", "{").replace(", }", "}").replace(",,", ",")
    out.append(ln)
t = "\n".join(out) + "\n"
if "ApprovalDecision" not in t.split("fn ")[0]:
    t = "use crate::{ApprovalDecision, ApprovalId, ApprovalRequest};\n" + t
p.write_text(t)
print("real_host ok")
# gpl + workflow: drop FakeHost from use only
for name in ["gpl.rs", "workflow.rs"]:
    p = Path("crates/host/src") / name
    t = p.read_text()
    ls = t.splitlines()
    out = []
    in_use = False
    for ln in ls:
        s = ln.strip()
        if s.startswith("use crate::{") and "};" in s:
            if "FakeHost" in s:
                ln = ln.replace(", FakeHost", "").replace("FakeHost, ", "").replace("FakeHost", "")
                ln = ln.replace("{, ", "{").replace(", }", "}").replace(",,", ",")
            out.append(ln)
            continue
        if s.startswith("use crate::{"):
            in_use = True
            out.append(ln)
            continue
        if in_use:
            if s in ("FakeHost,", "FakeHost"):
                continue
            if "FakeHost" in s:
                ln = ln.replace("FakeHost,", "").replace(", FakeHost", "").replace("FakeHost", "")
                if ln.strip() in ("", ","):
                    continue
            out.append(ln)
            if "};" in s:
                in_use = False
            continue
        out.append(ln)
    p.write_text("\n".join(out) + "\n")
    print("cleaned", name)
PY
cargo test -p entralith-host
