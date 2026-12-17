#!/usr/bin/env python3
"""Stone Ledger: audit.log -> tamper-evident chain.
- seal <audit.log>: writes <audit.log>.chain, one SHA256 per line, chained.
- verify <audit.log>: recomputes chain, FAIL if any line changed.
Original audit.log untouched, so all 15 proofs still pass.
"""
import hashlib, sys, pathlib
GEN = "ENTRALITH-GENESIS"
def seal(p):
    lines = pathlib.Path(p).read_text().splitlines()
    prev, out = GEN, []
    for ln in lines:
        h = hashlib.sha256((prev + "\n" + ln).encode()).hexdigest()
        out.append(h); prev = h
    pathlib.Path(str(p) + ".chain").write_text("\n".join(out) + "\n")
    print(f"sealed: {p} -> {len(out)} hashes, head={prev[:16]}")
    return prev
def verify(p):
    lines = pathlib.Path(p).read_text().splitlines()
    chain = pathlib.Path(str(p) + ".chain").read_text().splitlines()
    if len(lines) != len(chain):
        print(f"FAIL: {p} lines={len(lines)} chain={len(chain)} (truncated?)"); return False
    prev = GEN
    for i, ln in enumerate(lines):
        h = hashlib.sha256((prev + "\n" + ln).encode()).hexdigest()
        if h != chain[i]:
            print(f"FAIL: line {i+1} tampered"); print(f"  want {chain[i][:16]} got {h[:16]}"); return False
        prev = h
    print(f"STONE OK: {p} {len(lines)} lines, head={prev[:16]}"); return True
if __name__ == "__main__":
    cmd, f = sys.argv[1], sys.argv[2]
    seal(f) if cmd == "seal" else verify(f) if cmd == "verify" else print("usage: stone_ledger.py seal|verify <audit.log>")
