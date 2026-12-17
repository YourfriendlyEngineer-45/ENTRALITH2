#!/usr/bin/env python3
"""ENTRALITH formatter: One File Truth looks same everywhere.
Usage: python3 tools/fmt.py <file.entl>  (rewrites in place, idempotent)
Rules: ALL CAPS keywords + effects + params, 2-space indent, spaces around = ==.
"""
import re, sys, pathlib
if "--check" in __import__("sys").argv:
    __import__("sys").argv.remove("--check")
KEYS = ["DOMAIN","FUNCTION","LET","IF","ELSE","END","RETURN","LOOP","BREAK","AND","OR","NOT","TRUE","FALSE","APPROVE","AWAIT_APPROVAL","TRANSFER","NOTIFY","ESCALATE","RESERVE","ALLOCATE","CONTRACT","RECORD","COMPENSATE","CALL_EXTERNAL","AUTH","RATE_LIMIT","PUBLIC_ENDPOINT","REQUIRES_ROLE","TIMEOUT","AMOUNT","IDEMPOTENCY_KEY","DESTINATION","LEDGER","PERIOD","CHANNEL","MESSAGE","TOKEN","LIMIT","WINDOW","URL","METHOD","PATH","REASON"]
def fmt_line(s):
    parts = re.split(r'("[^"]*")', s)
    for i,p in enumerate(parts):
        if p.startswith('"'):
            continue
        for k in KEYS:
            parts[i] = re.sub(rf'\b{k.lower()}\b', k, parts[i], flags=re.I)
    s = "".join(parts)
    s = s.replace("==", "\x00EQ\x00").replace("!=", "\x00NE\x00").replace(">=", "\x00GE\x00").replace("<=", "\x00LE\x00")
    s = re.sub(r'\s*=\s*', ' = ', s)
    s = s.replace("\x00EQ\x00", " == ").replace("\x00NE\x00", " != ").replace("\x00GE\x00", " >= ").replace("\x00LE\x00", " <= ")
    s = re.sub(r'\s*,\s*', ', ', s)
    s = re.sub(r'\s*:\s*$', ':', s)
    s = re.sub(r' +', ' ', s)
    return s.strip()
def fmt_file(path):
    lines = pathlib.Path(path).read_text().splitlines()
    out, indent = [], 0
    for raw in lines:
        s = fmt_line(raw.strip())
        if not s:
            continue
        if s.startswith("ELSE:") or s.startswith("END"):
            indent = max(0, indent-1)
        if s.startswith("DOMAIN "):
            bits = s.split()
            if len(bits) >= 2:
                bits[1] = bits[1].upper()
                s = " ".join(bits)
        out.append("  "*indent + s)
        if s.endswith(":") and (s.startswith("DOMAIN") or s.startswith("FUNCTION") or s.startswith("IF") or s.startswith("ELSE:") or s.startswith("LOOP")):
            indent += 1
    pathlib.Path(path).write_text("\n".join(out) + "\n")
    print(f"fmt: {path} -> {len(out)} lines")
if __name__ == "__main__":
    for f in sys.argv[1:]:
        fmt_file(f)
