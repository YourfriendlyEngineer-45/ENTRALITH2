import pathlib
p = pathlib.Path("test_enterprise.sh")
t = p.read_text()
old = 'LINES=$(wc -l < "$LOG")'
new = 'LINES=$(grep -c "" "$LOG" || true)'
print("found:", t.count(old))
t = t.replace(old, new)
p.write_text(t)
print("patched")
