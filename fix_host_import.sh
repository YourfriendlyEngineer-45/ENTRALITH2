#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
root = Path("crates")
for p in list(root.rglob("*.rs")):
    t = p.read_text()
    orig = t
    if p.name == "real_host.rs":
        if t.count("Date") == 1:
            t = t.replace("Date, ", "")
    lines = t.splitlines()
    uses = [l for l in lines if l.strip().startswith("use ")]
    uses_txt = "\n".join(uses)
    has_host = bool(re.search(r"\bHost\b", uses_txt))
    non_use = "\n".join([l for l in lines if not l.strip().startswith("use ")])
    need_host = bool(re.search(r"\bHost\b", non_use))
    fake_in_use = "FakeHost" in uses_txt
    fake_in_code = "FakeHost" in non_use
    if need_host and not has_host:
        if fake_in_use and not fake_in_code:
            t = t.replace("FakeHost", "Host")
        elif "entralith_host" in uses_txt:
            t = t.replace("entralith_host::{", "entralith_host::{Host, ")
        elif "use crate::" in uses_txt:
            t = t.replace("use crate::{", "use crate::{Host, ", 1)
        else:
            t = "use crate::Host;\n" + t
    elif fake_in_use and not fake_in_code:
        t = t.replace("FakeHost,\n", "")
        t = t.replace("FakeHost,", "")
        t = t.replace(", FakeHost", "")
        t = t.replace("FakeHost", "")
    if "RealHost" in t and "RealHost" not in uses_txt:
        if "entralith_host::" in t:
            t = t.replace("entralith_host::{", "entralith_host::{RealHost, ", 1)
        elif p.parent.name == "cli":
            t = "use entralith_host::RealHost;\n" + t
    if t != orig:
        p.write_text(t)
        print("fixed", p)
PY
cargo test -p entralith-host
