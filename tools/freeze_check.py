#!/usr/bin/env python3
"""Freeze VM: opcodes + host are frozen. Business logic lives in .entl only.
- freeze: records SHA256 of VM + host files into spec/vm_freeze.sha256
- check: FAIL if VM changed since freeze. If you must change VM, re-freeze on purpose.
"""
import hashlib, sys, pathlib
FILES = ["crates/vm/src/opcode.rs", "crates/vm/src/effect_vm.rs", "crates/host/src/lib.rs", "crates/host/src/gpl.rs"]
def sha(p):
    return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()
def freeze():
    pathlib.Path("spec").mkdir(exist_ok=True)
    lines = [f"{sha(f)}  {f}" for f in FILES]
    pathlib.Path("spec/vm_freeze.sha256").write_text("\n".join(lines) + "\n")
    print("FROZEN:")
    for l in lines: print(" ", l[:16], l[17:])
def check():
    want = {}
    for ln in pathlib.Path("spec/vm_freeze.sha256").read_text().splitlines():
        h, f = ln.split("  "); want[f] = h
    ok = True
    for f in FILES:
        now = sha(f)
        if want.get(f) != now:
            print(f"FAIL: VM CHANGED: {f}"); print(f"  want {want.get(f,'?')[:16]} got {now[:16]}"); ok = False
        else:
            print(f"OK: {f} frozen {now[:16]}")
    print("VM FROZEN OK" if ok else "VM UNFROZEN - re-freeze only on purpose")
    return ok
if __name__ == "__main__":
    freeze() if sys.argv[1] == "freeze" else check() if sys.argv[1] == "check" else print("usage: freeze_check.py freeze|check")
