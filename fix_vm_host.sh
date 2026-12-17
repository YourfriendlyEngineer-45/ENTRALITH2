#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
for p in Path("crates/vm").rglob("*.rs"):
    t = p.read_text()
    o = t
    t = t.replace("use crate::Host;\n", "")
    t = t.replace("use crate::{Host, ", "use crate::{")
    t = t.replace("use crate::{Host}", "use crate::{}")
    lines = t.splitlines()
    out = []
    in_use = False
    for ln in lines:
        s = ln.strip()
        if s.startswith("use crate::{"):
            in_use = True
        if in_use and s == "Host,":
            continue
        out.append(ln)
        if in_use and s.endswith("};"):
            in_use = False
    t = "\n".join(out) + "\n" if out else t
    t = re.sub(r",\s*Host(?=[,}])", "", t)
    if t != o:
        p.write_text(t)
        print("fixed vm", p)
for p in Path("crates/cli").rglob("*.rs"):
    t = p.read_text()
    o = t
    if "use crate::Host;\n" in t:
        t = t.replace("use crate::Host;\n", "use entralith_host::Host;\n")
    if "use crate::{Host, " in t:
        t = t.replace("use crate::{Host, ", "use crate::{")
        if "entralith_host::Host" not in t:
            t = "use entralith_host::Host;\n" + t
    if t != o:
        p.write_text(t)
        print("fixed cli", p)
PY
cargo test -p entralith-vm
cargo test -p entralith-host
