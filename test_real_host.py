#!/usr/bin/env python3
"""Test RealHost: real HTTP (local), real SQLite, no double transfer."""
import threading, http.server, pathlib, shutil, sys
sys.path.insert(0, "tools")
from real_host import RealHost
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self): self.send_response(200); self.end_headers(); self.wfile.write(b'{"ok":true}')
    def log_message(self, *a): pass
srv = http.server.HTTPServer(("127.0.0.1", 8765), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
for f in ["real_ledger.db", "real_audit.log"]:
    pathlib.Path(f).unlink(missing_ok=True)
shutil.rmtree("outbox", ignore_errors=True)
h = RealHost()
assert h.auth("TOKEN-123", "K-AUTH")["allowed"] is True
assert h.rate_limit("U1", 2, "K-R1")["allowed"] is True
assert h.rate_limit("U1", 2, "K-R2")["allowed"] is True
assert h.rate_limit("U1", 2, "K-R3")["allowed"] is False
assert h.call_external("http://127.0.0.1:8765/charge", "POST", "5S", "K-EXT")["code"] == 200
assert h.call_external("http://127.0.0.1:8765/charge", "POST", "5S", "K-EXT")["code"] == 200
assert h.transfer(50000, "USD", "VENDOR-123", "K-XFER")["status"] == "transferred"
assert h.transfer(50000, "USD", "VENDOR-123", "K-XFER")["status"] == "transferred"
assert h.con.execute("SELECT COUNT(*) FROM transfers").fetchone()[0] == 1
assert h.record("PAYABLES", "2026-12", 50000, "K-REC")["status"] == "recorded"
assert h.notify("VENDOR-123", "EMAIL", "PAYMENT_SENT", "K-NOT")["status"] == "notified"
try:
    h.call_external("http://127.0.0.1:8765/FAIL", "POST", "5S", "K-FAIL"); assert False
except ValueError as e: assert "E_EXTERNAL_FAILED" in str(e)
assert h.compensate("K-XFER")["status"] == "compensated"
assert h.con.execute("SELECT COUNT(*) FROM transfers").fetchone()[0] == 0
print("REAL HOST: PASS=10 FAIL=0")
print("audit lines:", len(pathlib.Path("real_audit.log").read_text().splitlines()))
srv.shutdown()
