#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
python3 - << 'PY'
import pathlib, re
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

# --- FIX 1: lexer Token variants, robust. Old patch needed "Compensate,\n  If," ---
# Your file has keywords but no variants, so old string did not match.
# Insert after Compensate alone, no matter what follows it.
p = pathlib.Path("crates/lexer/src/lib.rs")
t = p.read_text()
if "  CallExternal," in t:
    print("lexer tokens: already present")
else:
    if "  Compensate,\n" in t:
        t = t.replace("  Compensate,\n", "  Compensate,\n  CallExternal,\n  Auth,\n  RateLimit,\n  PublicEndpoint,\n", 1)
        p.write_text(t)
        print("lexer tokens: fixed")
    else:
        print("lexer tokens: WARN Compensate not found")
# lexer keywords, in case they also missed
patch("crates/lexer/src/lib.rs",
  '          "COMPENSATE" => tokens.push(Token::Compensate),',
  '          "COMPENSATE" => tokens.push(Token::Compensate),\n          "CALL_EXTERNAL" => tokens.push(Token::CallExternal),\n          "AUTH" => tokens.push(Token::Auth),\n          "RATE_LIMIT" => tokens.push(Token::RateLimit),\n          "PUBLIC_ENDPOINT" => tokens.push(Token::PublicEndpoint),',
  "lexer keywords")

# --- FIX 2: checker array size. Old patch grew list 10 -> 14 but left "; 10]" ---
# Fix both: list if still short, size if still 10.
p = pathlib.Path("crates/checker/src/lib.rs")
t = p.read_text()
if '"CALL_EXTERNAL"' not in t:
    old_list = '["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE"]'
    new_list = '["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE", "CALL_EXTERNAL", "AUTH", "RATE_LIMIT", "PUBLIC_ENDPOINT"]'
    if old_list in t:
        t = t.replace(old_list, new_list, 1)
        print("checker list: fixed")
    else:
        print("checker list: WARN old list not found")
else:
    print("checker list: already 14 items")
# Fix return type: any size -> 14 in gpl_effect_names
t2 = re.sub(r"fn gpl_effect_names\(\) -> \[&'static str; \d+\]", "fn gpl_effect_names() -> [&'static str; 14]", t)
if t2 != t:
    print("checker size: fixed 10 -> 14")
    t = t2
else:
    print("checker size: already 14 or not found")
# Safety: if list has 14 but size still says 10 somewhere else, fix that too
if "[&'static str; 10]" in t and '"CALL_EXTERNAL"' in t:
    t = t.replace("[&'static str; 10]", "[&'static str; 14]")
    print("checker size: fixed stray 10")
p.write_text(t)
# checker required params, in case missed
patch("crates/checker/src/lib.rs",
  '      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {',
  '      if name.as_str() == "CALL_EXTERNAL" && (!seen.contains("URL") || !seen.contains("METHOD") || !seen.contains("TIMEOUT")) {\n        return Err(CheckError::new("E_MISSING_CALL_EXTERNAL_PARAM", "CALL_EXTERNAL must carry URL, METHOD and TIMEOUT"));\n      }\n      if name.as_str() == "AUTH" && !seen.contains("TOKEN") {\n        return Err(CheckError::new("E_MISSING_AUTH_PARAM", "AUTH must carry TOKEN"));\n      }\n      if name.as_str() == "RATE_LIMIT" && (!seen.contains("KEY") || !seen.contains("LIMIT")) {\n        return Err(CheckError::new("E_MISSING_RATE_LIMIT_PARAM", "RATE_LIMIT must carry KEY and LIMIT"));\n      }\n      if name.as_str() == "PUBLIC_ENDPOINT" && (!seen.contains("PATH") || !seen.contains("METHOD")) {\n        return Err(CheckError::new("E_MISSING_ENDPOINT_PARAM", "PUBLIC_ENDPOINT must carry PATH and METHOD"));\n      }\n      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {',
  "checker params")

# --- Re-apply rest, idempotent, in case any other patch also missed ---
patch("crates/parser/src/lib.rs",
  "      Token::Compensate => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"COMPENSATE\".to_string(), params })\n      },",
  "      Token::Compensate => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"COMPENSATE\".to_string(), params })\n      },\n      Token::CallExternal => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"CALL_EXTERNAL\".to_string(), params })\n      },\n      Token::Auth => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"AUTH\".to_string(), params })\n      },\n      Token::RateLimit => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"RATE_LIMIT\".to_string(), params })\n      },\n      Token::PublicEndpoint => {\n        let params = self.parse_gpl_params()?;\n        Ok(GplExpr::Effect { name: \"PUBLIC_ENDPOINT\".to_string(), params })\n      },",
  "parser gpl effects")
patch("crates/compiler/src/lib.rs",
  '      "COMPENSATE" => Ok(Opcode::Compensate),',
  '      "COMPENSATE" => Ok(Opcode::Compensate),\n      "CALL_EXTERNAL" => Ok(Opcode::CallExternal),\n      "AUTH" => Ok(Opcode::Auth),\n      "RATE_LIMIT" => Ok(Opcode::RateLimit),\n      "PUBLIC_ENDPOINT" => Ok(Opcode::PublicEndpoint),',
  "compiler opcode")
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
patch("crates/vm/src/effect_vm.rs",
  '      Opcode::Compensate => self.do_effect(offset, "compensate", "compensate"),',
  '      Opcode::Compensate => self.do_effect(offset, "compensate", "compensate"),\n      Opcode::CallExternal => self.do_effect(offset, "call_external", "call_external"),\n      Opcode::Auth => self.do_effect(offset, "auth", "auth"),\n      Opcode::RateLimit => self.do_effect(offset, "rate_limit", "rate_limit"),\n      Opcode::PublicEndpoint => self.do_effect(offset, "public_endpoint", "public_endpoint"),',
  "vm dispatch")
print("DONE fix2")
PY
echo "--- verify ---"
grep -n "CallExternal\|Auth\|RateLimit\|PublicEndpoint" crates/lexer/src/lib.rs | head -20
grep -n "gpl_effect_names" -A 2 crates/checker/src/lib.rs | head -10
echo "DONE. Run: cargo test --workspace"
