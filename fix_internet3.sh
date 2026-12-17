#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
python3 - << 'PY'
import pathlib
def patch(path, old, new, label):
    p = pathlib.Path(path)
    t = p.read_text()
    if new.strip() in t:
        print(f"{label}: already present")
        return
    if old not in t:
        print(f"{label}: WARN old not found")
        return
    p.write_text(t.replace(old, new, 1))
    print(f"{label}: patched")
def patch_all(path, old, new, label):
    p = pathlib.Path(path)
    t = p.read_text()
    if new.strip() in t:
        print(f"{label}: already present")
        return
    if old not in t:
        print(f"{label}: WARN old not found")
        return
    p.write_text(t.replace(old, new))
    print(f"{label}: patched all")

# --- FIX A: lexer missing-docs. Bare variants -> documented variants ---
p = pathlib.Path("crates/lexer/src/lib.rs")
t = p.read_text()
if "/// CALL_EXTERNAL effect." in t:
    print("lexer docs: already present")
else:
    bare = "  CallExternal,\n  Auth,\n  RateLimit,\n  PublicEndpoint,\n"
    doced = "  /// CALL_EXTERNAL effect.\n  CallExternal,\n  /// AUTH effect.\n  Auth,\n  /// RATE_LIMIT effect.\n  RateLimit,\n  /// PUBLIC_ENDPOINT effect.\n  PublicEndpoint,\n"
    if bare in t:
        p.write_text(t.replace(bare, doced, 1))
        print("lexer docs: fixed")
    else:
        # Variants missing entirely, insert with docs after Compensate
        if "  Compensate,\n" in t:
            t = t.replace("  Compensate,\n", "  Compensate,\n" + doced, 1)
            p.write_text(t)
            print("lexer docs: inserted variants with docs")
        else:
            print("lexer docs: WARN Compensate not found")

# --- FIX B0: checker size, in case fix2 did not stick. List 14 needs size 14. ---
import re as _re2
_pc = pathlib.Path("crates/checker/src/lib.rs")
_tc = _pc.read_text()
_tc2 = _re2.sub(r"fn gpl_effect_names\(\) -> \[&'static str; \d+\]", "fn gpl_effect_names() -> [&'static str; 14]", _tc)
if _tc2 != _tc:
    print("checker size: fixed -> 14")
    _tc = _tc2
else:
    print("checker size: already 14")
if "[&'static str; 10]" in _tc and '"CALL_EXTERNAL"' in _tc:
    _tc = _tc.replace("[&'static str; 10]", "[&'static str; 14]")
    print("checker size: fixed stray 10")
_pc.write_text(_tc)

# --- FIX B: Capabilities struct. Old patch needed can_record + } adjacency. ---
# Insert after can_record alone, with docs. Pub fields need docs or missing-docs warns.
p = pathlib.Path("crates/host/src/lib.rs")
t = p.read_text()
if "pub can_call_external: bool," in t:
    print("capabilities struct: already present")
else:
    anchor = "  pub can_record: bool,\n"
    if anchor in t:
        add = anchor + "  /// Can call external systems via CALL_EXTERNAL.\n  pub can_call_external: bool,\n  /// Can check auth via AUTH.\n  pub can_auth: bool,\n  /// Can check rate limit via RATE_LIMIT.\n  pub can_rate_limit: bool,\n  /// Can register public endpoints via PUBLIC_ENDPOINT.\n  pub can_public_endpoint: bool,\n"
        p.write_text(t.replace(anchor, add, 1))
        print("capabilities struct: fixed")
    else:
        print("capabilities struct: WARN can_record not found")
# Capabilities impl, in case it also missed
t = p.read_text()
if "can_call_external: true" in t:
    print("capabilities impl: already present")
else:
    if "can_record: true }" in t:
        t = t.replace("can_record: true }", "can_record: true, can_call_external: true, can_auth: true, can_rate_limit: true, can_public_endpoint: true }", 1)
        p.write_text(t)
        print("capabilities impl: fixed")
    elif "can_record: true," in t:
        t = t.replace("can_record: true,", "can_record: true, can_call_external: true, can_auth: true, can_rate_limit: true, can_public_endpoint: true,", 1)
        p.write_text(t)
        print("capabilities impl: fixed comma form")
    else:
        print("capabilities impl: WARN can_record true not found")

# --- FIX C: FakeHost fields + init, robust anchor only ---
t = pathlib.Path("crates/host/src/lib.rs").read_text()
if "fail_external: bool," in t:
    print("host fields: already present")
else:
    if "  fail_notify: bool,\n" in t:
        t = t.replace("  fail_notify: bool,\n", "  fail_notify: bool,\n  fail_external: bool,\n  external_calls: Vec<BTreeMap<String, Value>>,\n  external_keys: BTreeSet<String>,\n  auth_calls: Vec<BTreeMap<String, Value>>,\n  rate_limits: BTreeMap<String, i64>,\n  endpoints: Vec<BTreeMap<String, Value>>,\n", 1)
        pathlib.Path("crates/host/src/lib.rs").write_text(t)
        print("host fields: fixed")
    else:
        print("host fields: WARN fail_notify bool not found")
t = pathlib.Path("crates/host/src/lib.rs").read_text()
if "fail_external: false," in t:
    print("host init: already present")
else:
    if "      fail_notify: false,\n" in t:
        t = t.replace("      fail_notify: false,\n", "      fail_notify: false,\n      fail_external: false,\n      external_calls: Vec::new(),\n      external_keys: BTreeSet::new(),\n      auth_calls: Vec::new(),\n      rate_limits: BTreeMap::new(),\n      endpoints: Vec::new(),\n", 1)
        pathlib.Path("crates/host/src/lib.rs").write_text(t)
        print("host init: fixed")
    else:
        print("host init: WARN fail_notify false not found")
print("DONE fix3 part 1")
PY
python3 - << 'PY'
import pathlib
def patch_all(path, old, new, label):
    p = pathlib.Path(path)
    t = p.read_text()
    if new.strip() in t:
        print(f"{label}: already present")
        return
    if old not in t:
        print(f"{label}: WARN old not found")
        return
    p.write_text(t.replace(old, new))
    print(f"{label}: patched all")
# FakeHost internet methods, only if missing
p = pathlib.Path("crates/host/src/lib.rs")
t = p.read_text()
if "fn call_external" in t:
    print("host internet methods: already present")
else:
    anchor = "  /// All compensations run. For tests."
    if anchor not in t:
        print("host internet methods: WARN compensations anchor not found")
    else:
        methods = "  /// Force external call to fail, to test TIMEOUT and COMPENSATE.\n  pub fn set_fail_external(&mut self, fail: bool) {\n    self.fail_external = fail;\n  }\n  /// All external calls recorded. For tests.\n  #[must_use]\n  pub fn external_calls(&self) -> &[BTreeMap<String, Value>] {\n    &self.external_calls\n  }\n  /// All auth checks recorded. For tests.\n  #[must_use]\n  pub fn auth_calls(&self) -> &[BTreeMap<String, Value>] {\n    &self.auth_calls\n  }\n  /// All public endpoints recorded. For tests.\n  #[must_use]\n  pub fn endpoints(&self) -> &[BTreeMap<String, Value>] {\n    &self.endpoints\n  }\n  /// Call an external system. No raw fetch. Idempotent on key. Fail-closed.\n  ///\n  /// # Errors\n  /// Returns `E_EXTERNAL_FAILED` on fail_external or FAIL in URL, `E_TIMEOUT` on TIMEOUT 0S, `E_MISSING_URL` on empty URL.\n  pub fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {\n    if self.external_keys.contains(idempotency_key) {\n      let mut out = BTreeMap::new();\n      out.insert(\"status\".to_string(), Value::Str(\"ALREADY_CALLED\".to_string()));\n      out.insert(\"code\".to_string(), Value::Int(200));\n      return Ok(out);\n    }\n    let url = match inputs.get(\"url\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let method = match inputs.get(\"method\") { Some(Value::Str(s)) => s.clone(), _ => \"GET\".to_string() };\n    let timeout = match inputs.get(\"timeout\") { Some(Value::Str(s)) => s.clone(), _ => \"5S\".to_string() };\n    if url.is_empty() { return Err(Error::new(\"E_MISSING_URL\", \"CALL_EXTERNAL needs URL\")); }\n    if timeout == \"0S\" { return Err(Error::new(\"E_TIMEOUT\", \"CALL_EXTERNAL timed out\")); }\n    if self.fail_external || url.contains(\"FAIL\") { return Err(Error::new(\"E_EXTERNAL_FAILED\", \"CALL_EXTERNAL failed: simulated external error\")); }\n    self.external_keys.insert(idempotency_key.to_string());\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.external_calls.push(stored);\n    self.calls.push(HostRequest { effect: \"call_external\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    out.insert(\"status\".to_string(), Value::Str(\"OK\".to_string()));\n    out.insert(\"code\".to_string(), Value::Int(200));\n    out.insert(\"body\".to_string(), Value::Str(\"OK\".to_string()));\n    out.insert(\"url\".to_string(), Value::Str(url));\n    out.insert(\"method\".to_string(), Value::Str(method));\n    Ok(out)\n  }\n  /// Check auth. Never errors. DENIED is a result, not a crash.\n  #[must_use]\n  pub fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {\n    let token = match inputs.get(\"token\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let allowed = !token.is_empty() && token != \"DENIED-TOKEN\" && token != \"INVALID\";\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.auth_calls.push(stored);\n    self.calls.push(HostRequest { effect: \"auth\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    let status = if allowed { \"ALLOWED\" } else { \"DENIED\" };\n    out.insert(\"status\".to_string(), Value::Str(status.to_string()));\n    out.insert(\"allowed\".to_string(), Value::Bool(allowed));\n    out\n  }\n  /// Check rate limit for KEY. Counts per KEY. Over LIMIT is LIMITED.\n  #[must_use]\n  pub fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {\n    let limit_key = match inputs.get(\"key\") { Some(Value::Str(s)) => s.clone(), _ => \"default\".to_string() };\n    let limit = match inputs.get(\"limit\") { Some(Value::Int(i)) => *i, _ => 10 };\n    let count = self.rate_limits.entry(limit_key.clone()).or_insert(0);\n    *count += 1;\n    let current = *count;\n    self.calls.push(HostRequest { effect: \"rate_limit\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    if current > limit {\n      out.insert(\"status\".to_string(), Value::Str(\"LIMITED\".to_string()));\n      out.insert(\"allowed\".to_string(), Value::Bool(false));\n      out.insert(\"remaining\".to_string(), Value::Int(0));\n    } else {\n      out.insert(\"status\".to_string(), Value::Str(\"ALLOWED\".to_string()));\n      out.insert(\"allowed\".to_string(), Value::Bool(true));\n      out.insert(\"remaining\".to_string(), Value::Int(limit - current));\n    }\n    out\n  }\n  /// Register a public endpoint. No raw server. Host decides how to serve.\n  ///\n  /// # Errors\n  /// Returns `E_MISSING_PATH` on empty PATH.\n  pub fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {\n    let path = match inputs.get(\"path\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let method = match inputs.get(\"method\") { Some(Value::Str(s)) => s.clone(), _ => \"GET\".to_string() };\n    if path.is_empty() { return Err(Error::new(\"E_MISSING_PATH\", \"PUBLIC_ENDPOINT needs PATH\")); }\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.endpoints.push(stored);\n    self.calls.push(HostRequest { effect: \"public_endpoint\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    out.insert(\"status\".to_string(), Value::Str(\"REGISTERED\".to_string()));\n    out.insert(\"path\".to_string(), Value::Str(path));\n    out.insert(\"method\".to_string(), Value::Str(method));\n    Ok(out)\n  }\n"
        t = t.replace(anchor, methods + anchor, 1)
        p.write_text(t)
        print("host internet methods: fixed")
patch_all("crates/host/src/gpl.rs",
  '    "fail-notify" => host.set_fail_notify(true),',
  '    "fail-notify" => host.set_fail_notify(true),\n    "fail-external" => host.set_fail_external(true),',
  "gpl fail-external mode")
patch_all("crates/host/src/gpl.rs",
  '          "compensate" => {',
  '          "call_external" => host.call_external(&key, in_map.clone()),\n          "auth" => Ok(host.auth(&key, in_map.clone())),\n          "rate_limit" => Ok(host.rate_limit(&key, in_map.clone())),\n          "public_endpoint" => host.public_endpoint(&key, in_map.clone()),\n          "compensate" => {',
  "gpl internet arms")
print("DONE fix3 part 2")
PY
echo "--- verify ---"
grep -n "CallExternal\|can_call_external" crates/lexer/src/lib.rs crates/host/src/lib.rs | head -30
grep -n "gpl_effect_names" -A 2 crates/checker/src/lib.rs | head -5
echo "DONE. Run: cargo test --workspace"
