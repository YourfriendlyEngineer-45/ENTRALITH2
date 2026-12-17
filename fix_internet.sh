#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
cp crates/lexer/src/lib.rs crates/lexer/src/lib.rs.bak4 2>/dev/null || true
cp crates/parser/src/lib.rs crates/parser/src/lib.rs.bak4 2>/dev/null || true
cp crates/checker/src/lib.rs crates/checker/src/lib.rs.bak4 2>/dev/null || true
cp crates/compiler/src/lib.rs crates/compiler/src/lib.rs.bak4 2>/dev/null || true
cp crates/vm/src/opcode.rs crates/vm/src/opcode.rs.bak4 2>/dev/null || true
cp crates/vm/src/effect_vm.rs crates/vm/src/effect_vm.rs.bak4 2>/dev/null || true
cp crates/host/src/lib.rs crates/host/src/lib.rs.bak4 2>/dev/null || true
cp crates/host/src/gpl.rs crates/host/src/gpl.rs.bak4 2>/dev/null || true
python3 - << 'PY'
import pathlib
def patch(path, old, new, label):
    p = pathlib.Path(path)
    t = p.read_text()
    if new.strip() in t:
        print(f"{label}: already present")
        return
    if old not in t:
        print(f"{label}: WARN old not found in {path}")
        return
    t = t.replace(old, new, 1)
    p.write_text(t)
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
    t = t.replace(old, new)
    p.write_text(t)
    print(f"{label}: patched all")

# 1. LEXER: new tokens
patch("crates/lexer/src/lib.rs",
  "  Compensate,\n  If,",
  "  Compensate,\n  CallExternal,\n  Auth,\n  RateLimit,\n  PublicEndpoint,\n  If,",
  "lexer tokens")
patch("crates/lexer/src/lib.rs",
  '          "COMPENSATE" => tokens.push(Token::Compensate),',
  '          "COMPENSATE" => tokens.push(Token::Compensate),\n          "CALL_EXTERNAL" => tokens.push(Token::CallExternal),\n          "AUTH" => tokens.push(Token::Auth),\n          "RATE_LIMIT" => tokens.push(Token::RateLimit),\n          "PUBLIC_ENDPOINT" => tokens.push(Token::PublicEndpoint),',
  "lexer keywords")

# 2. PARSER: GPL effects
patch("crates/parser/src/lib.rs",
  "      Token::Compensate => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"COMPENSATE\".to_string(), params })\n      },",
  "      Token::Compensate => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"COMPENSATE\".to_string(), params })\n      },\n      Token::CallExternal => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"CALL_EXTERNAL\".to_string(), params })\n      },\n      Token::Auth => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"AUTH\".to_string(), params })\n      },\n      Token::RateLimit => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"RATE_LIMIT\".to_string(), params })\n      },\n      Token::PublicEndpoint => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"PUBLIC_ENDPOINT\".to_string(), params })\n      },",
  "parser gpl effects")

# 3. CHECKER: names + required params
patch("crates/checker/src/lib.rs",
  '["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE"]',
  '["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE", "CALL_EXTERNAL", "AUTH", "RATE_LIMIT", "PUBLIC_ENDPOINT"]',
  "checker names")
patch("crates/checker/src/lib.rs",
  '      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {',
  '      if name.as_str() == "CALL_EXTERNAL" && (!seen.contains("URL") || !seen.contains("METHOD") || !seen.contains("TIMEOUT")) {\n        return Err(CheckError::new("E_MISSING_CALL_EXTERNAL_PARAM", "CALL_EXTERNAL must carry URL, METHOD and TIMEOUT"));\n      }\n      if name.as_str() == "AUTH" && !seen.contains("TOKEN") {\n        return Err(CheckError::new("E_MISSING_AUTH_PARAM", "AUTH must carry TOKEN"));\n      }\n      if name.as_str() == "RATE_LIMIT" && (!seen.contains("KEY") || !seen.contains("LIMIT")) {\n        return Err(CheckError::new("E_MISSING_RATE_LIMIT_PARAM", "RATE_LIMIT must carry KEY and LIMIT"));\n      }\n      if name.as_str() == "PUBLIC_ENDPOINT" && (!seen.contains("PATH") || !seen.contains("METHOD")) {\n        return Err(CheckError::new("E_MISSING_ENDPOINT_PARAM", "PUBLIC_ENDPOINT must carry PATH and METHOD"));\n      }\n      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {',
  "checker params")

# 4. COMPILER: opcode mapping
patch("crates/compiler/src/lib.rs",
  '      "COMPENSATE" => Ok(Opcode::Compensate),',
  '      "COMPENSATE" => Ok(Opcode::Compensate),\n      "CALL_EXTERNAL" => Ok(Opcode::CallExternal),\n      "AUTH" => Ok(Opcode::Auth),\n      "RATE_LIMIT" => Ok(Opcode::RateLimit),\n      "PUBLIC_ENDPOINT" => Ok(Opcode::PublicEndpoint),',
  "compiler opcode")

# 5. VM OPCODE: variants + fuel + stack
patch("crates/vm/src/opcode.rs",
  "  /// Yield compensate effect.\n  Compensate,",
  "  /// Yield compensate effect.\n  Compensate,\n  /// Yield call_external effect. No raw fetch. Host resolves it.\n  CallExternal,\n  /// Yield auth effect.\n  Auth,\n  /// Yield rate_limit effect.\n  RateLimit,\n  /// Yield public_endpoint effect.\n  PublicEndpoint,",
  "vm opcode variants")
patch("crates/vm/src/opcode.rs",
  "      Self::Compensate => 5,",
  "      Self::Compensate => 5,\n      Self::CallExternal => 10,\n      Self::Auth => 5,\n      Self::RateLimit => 3,\n      Self::PublicEndpoint => 3,",
  "vm fuel")
patch("crates/vm/src/opcode.rs",
  "      Self::Compensate => 0,",
  "      Self::Compensate => 0,\n      Self::CallExternal => 0,\n      Self::Auth => 0,\n      Self::RateLimit => 0,\n      Self::PublicEndpoint => 0,",
  "vm stack")

# 6. VM EFFECT_VM: dispatch
patch("crates/vm/src/effect_vm.rs",
  '      Opcode::Compensate => self.do_effect(offset, "compensate", "compensate"),',
  '      Opcode::Compensate => self.do_effect(offset, "compensate", "compensate"),\n      Opcode::CallExternal => self.do_effect(offset, "call_external", "call_external"),\n      Opcode::Auth => self.do_effect(offset, "auth", "auth"),\n      Opcode::RateLimit => self.do_effect(offset, "rate_limit", "rate_limit"),\n      Opcode::PublicEndpoint => self.do_effect(offset, "public_endpoint", "public_endpoint"),',
  "vm dispatch")
# 7. HOST lib: Capabilities
patch("crates/host/src/lib.rs",
  "  pub can_contract: bool,\n  pub can_record: bool,\n}",
  "  pub can_contract: bool,\n  pub can_record: bool,\n  pub can_call_external: bool,\n  pub can_auth: bool,\n  pub can_rate_limit: bool,\n  pub can_public_endpoint: bool,\n}",
  "host capabilities struct")
patch("crates/host/src/lib.rs",
  "    Capabilities { can_approve: true, can_notify: true, can_transfer: true, can_escalate: true, can_reserve: true, can_allocate: true, can_contract: true, can_record: true }",
  "    Capabilities { can_approve: true, can_notify: true, can_transfer: true, can_escalate: true, can_reserve: true, can_allocate: true, can_contract: true, can_record: true, can_call_external: true, can_auth: true, can_rate_limit: true, can_public_endpoint: true }",
  "host capabilities impl")
# 7b. HOST lib: FakeHost fields
patch("crates/host/src/lib.rs",
  "  fail_notify: bool,\n  clock_unix: u64,\n}",
  "  fail_notify: bool,\n  fail_external: bool,\n  external_calls: Vec<BTreeMap<String, Value>>,\n  external_keys: BTreeSet<String>,\n  auth_calls: Vec<BTreeMap<String, Value>>,\n  rate_limits: BTreeMap<String, i64>,\n  endpoints: Vec<BTreeMap<String, Value>>,\n  clock_unix: u64,\n}",
  "host fields")
# 7c. HOST lib: FakeHost new() init - find fail_notify: false,
patch("crates/host/src/lib.rs",
  "      fail_notify: false,\n      clock_unix: 1_700_000_000,",
  "      fail_notify: false,\n      fail_external: false,\n      external_calls: Vec::new(),\n      external_keys: BTreeSet::new(),\n      auth_calls: Vec::new(),\n      rate_limits: BTreeMap::new(),\n      endpoints: Vec::new(),\n      clock_unix: 1_700_000_000,",
  "host new init")
# 7d. HOST lib: setters + getters + methods before compensate
patch("crates/host/src/lib.rs",
  "  /// All compensations run. For tests.",
  "  /// Force external call to fail, to test TIMEOUT and COMPENSATE.\n  pub fn set_fail_external(&mut self, fail: bool) {\n    self.fail_external = fail;\n  }\n  /// All external calls recorded. For tests.\n  #[must_use]\n  pub fn external_calls(&self) -> &[BTreeMap<String, Value>] {\n    &self.external_calls\n  }\n  /// All auth checks recorded. For tests.\n  #[must_use]\n  pub fn auth_calls(&self) -> &[BTreeMap<String, Value>] {\n    &self.auth_calls\n  }\n  /// All public endpoints recorded. For tests.\n  #[must_use]\n  pub fn endpoints(&self) -> &[BTreeMap<String, Value>] {\n    &self.endpoints\n  }\n  /// Call an external system. No raw fetch. Idempotent on key. Fail-closed.\n  ///\n  /// # Errors\n  /// Returns `E_EXTERNAL_FAILED` on fail_external or FAIL in URL, `E_TIMEOUT` on TIMEOUT 0S, `E_MISSING_URL` on empty URL.\n  pub fn call_external(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {\n    if self.external_keys.contains(idempotency_key) {\n      let mut out = BTreeMap::new();\n      out.insert(\"status\".to_string(), Value::Str(\"ALREADY_CALLED\".to_string()));\n      out.insert(\"code\".to_string(), Value::Int(200));\n      return Ok(out);\n    }\n    let url = match inputs.get(\"url\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let method = match inputs.get(\"method\") { Some(Value::Str(s)) => s.clone(), _ => \"GET\".to_string() };\n    let timeout = match inputs.get(\"timeout\") { Some(Value::Str(s)) => s.clone(), _ => \"5S\".to_string() };\n    if url.is_empty() { return Err(Error::new(\"E_MISSING_URL\", \"CALL_EXTERNAL needs URL\")); }\n    if timeout == \"0S\" { return Err(Error::new(\"E_TIMEOUT\", \"CALL_EXTERNAL timed out\")); }\n    if self.fail_external || url.contains(\"FAIL\") { return Err(Error::new(\"E_EXTERNAL_FAILED\", \"CALL_EXTERNAL failed: simulated external error\")); }\n    self.external_keys.insert(idempotency_key.to_string());\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.external_calls.push(stored);\n    self.calls.push(HostRequest { effect: \"call_external\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    out.insert(\"status\".to_string(), Value::Str(\"OK\".to_string()));\n    out.insert(\"code\".to_string(), Value::Int(200));\n    out.insert(\"body\".to_string(), Value::Str(\"OK\".to_string()));\n    out.insert(\"url\".to_string(), Value::Str(url));\n    out.insert(\"method\".to_string(), Value::Str(method));\n    Ok(out)\n  }\n  /// Check auth. Never errors. DENIED is a result, not a crash.\n  #[must_use]\n  pub fn auth(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {\n    let token = match inputs.get(\"token\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let allowed = !token.is_empty() && token != \"DENIED-TOKEN\" && token != \"INVALID\";\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.auth_calls.push(stored);\n    self.calls.push(HostRequest { effect: \"auth\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    let status = if allowed { \"ALLOWED\" } else { \"DENIED\" };\n    out.insert(\"status\".to_string(), Value::Str(status.to_string()));\n    out.insert(\"allowed\".to_string(), Value::Bool(allowed));\n    out\n  }\n  /// Check rate limit for KEY. Counts per KEY. Over LIMIT is LIMITED.\n  #[must_use]\n  pub fn rate_limit(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> BTreeMap<String, Value> {\n    let limit_key = match inputs.get(\"key\") { Some(Value::Str(s)) => s.clone(), _ => \"default\".to_string() };\n    let limit = match inputs.get(\"limit\") { Some(Value::Int(i)) => *i, _ => 10 };\n    let count = self.rate_limits.entry(limit_key.clone()).or_insert(0);\n    *count += 1;\n    let current = *count;\n    self.calls.push(HostRequest { effect: \"rate_limit\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    if current > limit {\n      out.insert(\"status\".to_string(), Value::Str(\"LIMITED\".to_string()));\n      out.insert(\"allowed\".to_string(), Value::Bool(false));\n      out.insert(\"remaining\".to_string(), Value::Int(0));\n    } else {\n      out.insert(\"status\".to_string(), Value::Str(\"ALLOWED\".to_string()));\n      out.insert(\"allowed\".to_string(), Value::Bool(true));\n      out.insert(\"remaining\".to_string(), Value::Int(limit - current));\n    }\n    out\n  }\n  /// Register a public endpoint. No raw server. Host decides how to serve.\n  ///\n  /// # Errors\n  /// Returns `E_MISSING_PATH` on empty PATH.\n  pub fn public_endpoint(&mut self, idempotency_key: &str, inputs: BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, Error> {\n    let path = match inputs.get(\"path\") { Some(Value::Str(s)) => s.clone(), _ => String::new() };\n    let method = match inputs.get(\"method\") { Some(Value::Str(s)) => s.clone(), _ => \"GET\".to_string() };\n    if path.is_empty() { return Err(Error::new(\"E_MISSING_PATH\", \"PUBLIC_ENDPOINT needs PATH\")); }\n    let mut stored = inputs.clone();\n    stored.insert(\"idempotency_key\".to_string(), Value::Str(idempotency_key.to_string()));\n    self.endpoints.push(stored);\n    self.calls.push(HostRequest { effect: \"public_endpoint\".to_string(), idempotency_key: idempotency_key.to_string(), inputs });\n    let mut out = BTreeMap::new();\n    out.insert(\"status\".to_string(), Value::Str(\"REGISTERED\".to_string()));\n    out.insert(\"path\".to_string(), Value::Str(path));\n    out.insert(\"method\".to_string(), Value::Str(method));\n    Ok(out)\n  }\n  /// All compensations run. For tests.",
  "host internet methods")

# 8. HOST GPL: modes
patch_all("crates/host/src/gpl.rs",
  '    "fail-notify" => host.set_fail_notify(true),',
  '    "fail-notify" => host.set_fail_notify(true),\n    "fail-external" => host.set_fail_external(true),',
  "gpl fail-external mode")
# 8b. HOST GPL: effect arms before compensate (both run_gpl and run_gpl_persistent)
patch_all("crates/host/src/gpl.rs",
  '          "compensate" => {',
  '          "call_external" => host.call_external(&key, in_map.clone()),\n          "auth" => Ok(host.auth(&key, in_map.clone())),\n          "rate_limit" => Ok(host.rate_limit(&key, in_map.clone())),\n          "public_endpoint" => host.public_endpoint(&key, in_map.clone()),\n          "compensate" => {',
  "gpl internet arms")

print("DONE internet patch")
PY
cat > examples/gpl/internet_checkout.entl << 'EOF'
# INTERNET CHECKOUT: PUBLIC_ENDPOINT -> AUTH -> RATE_LIMIT -> CALL_EXTERNAL -> TRANSFER.
# Internet Mode v1. No raw fetch. Every external step is an effect:
# PUBLIC_ENDPOINT registers the API, AUTH is a result not a crash,
# RATE_LIMIT counts per KEY, CALL_EXTERNAL is idempotent + TIMEOUT + fail-closed.
# Run: cargo run -p entralith-cli -- run examples/gpl/internet_checkout.entl approved
# Run again: cached, transfers this run 0, external calls still 1 in log.
DOMAIN COMMERCIAL:
  LET EP = PUBLIC_ENDPOINT(PATH = "/checkout", METHOD = "POST", IDEMPOTENCY_KEY = "WEB-001-EP")
  LET A = AUTH(TOKEN = "TOKEN-123", IDEMPOTENCY_KEY = "WEB-001-AUTH")
  IF A.STATUS == "ALLOWED":
    LET R = RATE_LIMIT(KEY = "USER-123", LIMIT = 10, WINDOW = "60S", IDEMPOTENCY_KEY = "WEB-001-RATE")
    IF R.STATUS == "ALLOWED":
      LET EXT = CALL_EXTERNAL(URL = "HTTPS://PAYMENTS.EXAMPLE.COM/CHARGE", METHOD = "POST", TIMEOUT = "5S", IDEMPOTENCY_KEY = "WEB-001-EXT")
      LET T = TRANSFER(AMOUNT = 100.00 USD, DESTINATION = "VENDOR-123", IDEMPOTENCY_KEY = "WEB-001-XFER")
      RETURN T.STATUS
    ELSE:
      RETURN "RATE_LIMITED"
    END
  ELSE:
    RETURN "DENIED"
  END
EOF
echo "--- verify ---"
grep -rn "CALL_EXTERNAL\|call_external" crates/lexer/src/lib.rs crates/parser/src/lib.rs crates/checker/src/lib.rs crates/compiler/src/lib.rs crates/vm/src/opcode.rs crates/vm/src/effect_vm.rs crates/host/src/lib.rs crates/host/src/gpl.rs | head -30
echo "DONE. Test: cargo test --workspace"
