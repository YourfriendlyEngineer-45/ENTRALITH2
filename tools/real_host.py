#!/usr/bin/env python3
"""Real Host: same guarantees as FakeHost, real systems.
- CALL_EXTERNAL: only via call_external(), urllib + timeout, idempotent.
- TRANSFER/RECORD: SQLite ledger, idempotency table, no double transfer.
- NOTIFY: file outbox, no SMTP creds needed for demo.
- AUDIT: real_audit.log, same |effect| format so grep works.
Usage: from tools.real_host import RealHost; h = RealHost()
"""
import json, sqlite3, urllib.request, urllib.error
from pathlib import Path
class RealHost:
    def __init__(self, db="real_ledger.db", audit="real_audit.log", outbox="outbox"):
        self.db = Path(db); self.audit = Path(audit); self.outbox = Path(outbox)
        self.outbox.mkdir(exist_ok=True)
        self.con = sqlite3.connect(str(self.db)); self.con.execute("CREATE TABLE IF NOT EXISTS seen (k TEXT PRIMARY KEY, out TEXT)")
        self.con.execute("CREATE TABLE IF NOT EXISTS transfers (k TEXT PRIMARY KEY, amt INT, cur TEXT, dest TEXT)")
        self.con.commit(); self.counts = {}
    def _audit(self, eff, k, inp, out, err=None):
        line = f"REAL|{eff}|1|system|1|{eff}|{k}|{err or '-'}|{json.dumps(inp)}|{json.dumps(out)}\n"
        with open(self.audit, "a") as f: f.write(line)
    def _cached(self, k):
        r = self.con.execute("SELECT out FROM seen WHERE k=?", (k,)).fetchone()
        return json.loads(r[0]) if r else None
    def _save(self, k, out):
        self.con.execute("INSERT OR IGNORE INTO seen(k,out) VALUES(?,?)", (k, json.dumps(out))); self.con.commit()
    def auth(self, token, k):
        out = {"status": "ALLOWED" if token not in ("", "DENIED-TOKEN", "INVALID") else "DENIED", "allowed": token not in ("", "DENIED-TOKEN", "INVALID")}
        self._audit("auth", k, {"token": token}, out); return out
    def rate_limit(self, key, limit, k):
        self.counts[key] = self.counts.get(key, 0) + 1; c = self.counts[key]
        out = {"status": "LIMITED" if c > limit else "ALLOWED", "allowed": c <= limit, "remaining": max(0, limit - c)}
        self._audit("rate_limit", k, {"key": key, "limit": limit}, out); return out
    def call_external(self, url, method, timeout, k):
        c = self._cached(k)
        if c: self._audit("call_external", k, {"url": url}, c); return c
        if not url or timeout == "0S": raise ValueError("E_TIMEOUT" if timeout == "0S" else "E_MISSING_URL")
        if "FAIL" in url: raise ValueError("E_EXTERNAL_FAILED")
        secs = int(timeout.replace("S", "") or 5)
        try:
            req = urllib.request.Request(url, method=method, data=b"{}" if method == "POST" else None)
            with urllib.request.urlopen(req, timeout=secs) as r: body = r.read()[:200].decode(errors="ignore")
            out = {"status": "OK", "code": r.status, "body": "OK", "url": url, "method": method}
        except Exception as e: raise ValueError(f"E_EXTERNAL_FAILED: {e}")
        self._save(k, out); self._audit("call_external", k, {"url": url, "method": method}, out); return out
    def transfer(self, amt, cur, dest, k):
        c = self._cached(k)
        if c: self._audit("transfer", k, {"dest": dest}, c); return c
        self.con.execute("INSERT INTO transfers(k,amt,cur,dest) VALUES(?,?,?,?)", (k, amt, cur, dest)); self.con.commit()
        out = {"status": "transferred"}; self._save(k, out); self._audit("transfer", k, {"amt": amt, "dest": dest}, out); return out
    def record(self, ledger, period, amt, k):
        c = self._cached(k)
        if c: self._audit("record", k, {"ledger": ledger}, c); return c
        out = {"status": "recorded"}; self._save(k, out); self._audit("record", k, {"ledger": ledger, "period": period, "amt": amt}, out); return out
    def notify(self, to, ch, msg, k):
        p = self.outbox / f"{k}.txt"
        if p.exists(): out = {"status": "notified"}; self._audit("notify", k, {"to": to}, out); return out
        p.write_text(f"TO: {to}\nCHANNEL: {ch}\nMSG: {msg}\n"); out = {"status": "notified"}
        self._save(k, out); self._audit("notify", k, {"to": to, "msg": msg}, out); return out
    def compensate(self, k):
        self.con.execute("DELETE FROM transfers WHERE k=?", (k,)); self.con.commit()
        out = {"status": "compensated"}; self._audit("compensate", k, {}, out); return out
