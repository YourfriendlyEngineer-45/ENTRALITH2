#!/usr/bin/env python3
"""
fix_transfer.py - Fixes: expected IDENT, found Transfer

Root cause:
  Lexer turns TRANSFER into Token::Transfer (keyword), not Token::Ident.
  Parser used expect_ident() for:
    - STEP TRANSFER = TRANSFER(...)   -> step id
    - ON TRANSFER FAILED:           -> ON step id
  Both failed with: expected IDENT, found Transfer

Fix:
  Make expect_ident() accept keyword tokens and return their ALL CAPS text.
  So TRANSFER, NOTIFY, APPROVE, etc. work as step ids / ON ids.
  Also fixes parse_arg_value() for TRANSFER.ID refs.

Does NOT hide warnings. No #[allow]. Idempotent.
Usage:
  python3 fix_transfer.py
  python3 fix_transfer.py --repo /path/to/entralith
"""

import pathlib
import sys

KEYWORDS = [
    ("Workflow", "WORKFLOW"),
    ("Step", "STEP"),
    ("Approve", "APPROVE"),
    ("AwaitApproval", "AWAIT_APPROVAL"),
    ("Transfer", "TRANSFER"),
    ("Notify", "NOTIFY"),
    ("Escalate", "ESCALATE"),
    ("Reserve", "RESERVE"),
    ("Allocate", "ALLOCATE"),
    ("Contract", "CONTRACT"),
    ("Record", "RECORD"),
    ("Compensate", "COMPENSATE"),
    ("If", "IF"),
    ("Else", "ELSE"),
    ("On", "ON"),
    ("Failed", "FAILED"),
    ("Stop", "STOP"),
    ("Let", "LET"),
]

def find_repo_root(explicit=None):
    if explicit:
        p = pathlib.Path(explicit).resolve()
        if (p / "Cargo.toml").exists():
            return p
        print(f"ERROR: {p} has no Cargo.toml")
        sys.exit(1)
    for base in [pathlib.Path(__file__).resolve().parent, pathlib.Path.cwd()]:
        cur = base
        for _ in range(5):
            if (cur / "Cargo.toml").exists() and (cur / "crates").is_dir():
                return cur
            if cur.parent == cur:
                break
            cur = cur.parent
    print("ERROR: Could not find repo root (Cargo.toml + crates/)")
    sys.exit(1)

def fix_expect_ident(text: str) -> tuple[str, bool]:
    # Already fixed?
    if 'Token::Transfer => Ok("TRANSFER"' in text:
        return text, False
    old = """  fn expect_ident(&mut self) -> Result<String, ParseError> {
    match self.next() {
      Token::Ident(s) => Ok(s),
      other => Err(ParseError::new("E_PARSE", format!("expected IDENT, found {other:?}"))),
    }
  }"""
    if old not in text:
        print("ERROR: Could not find expect_ident() to patch. Parser file changed?")
        print("Look for: fn expect_ident")
        sys.exit(1)
    # Build new version
    arms = "\n".join([f'      Token::{k} => Ok("{v}".to_string()),' for k, v in KEYWORDS])
    new = f"""  fn expect_ident(&mut self) -> Result<String, ParseError> {{
    // IDENT position can also be a keyword when author uses an effect
    // name as a step id: STEP TRANSFER = TRANSFER(...) or ON TRANSFER FAILED:
    // Lexer turns TRANSFER into Token::Transfer, not Token::Ident,
    // so accept keywords here and return their ALL CAPS text.
    match self.next() {{
      Token::Ident(s) => Ok(s),
{arms}
      other => Err(ParseError::new("E_PARSE", format!("expected IDENT, found {{other:?}}"))),
    }}
  }}"""
    return text.replace(old, new), True

def fix_parse_arg_value(text: str) -> tuple[str, bool]:
    # Fixes TRANSFER.ID refs: parse_arg_value matched only Token::Ident
    if "keyword_name_for_ref" in text:
        return text, False
    old = """  fn parse_arg_value(&mut self) -> Result<ArgValue, ParseError> {
    match self.next() {"""
    if old not in text:
        print("WARN: Could not find parse_arg_value() to patch, skipping that part")
        return text, False
    new = """  fn parse_arg_value(&mut self) -> Result<ArgValue, ParseError> {
    // If next token is a keyword used as a step name (TRANSFER.ID),
    // treat it as Ident/Ref. Peek first, don't consume if it's Str/Int/Decimal.
    // We handle it by checking the token before the main match.
    // Simplest: if peek is a keyword that can be a step name and the
    // following pattern is KEYWORD or KEYWORD . FIELD, consume it here.
    let peeked = self.peek().clone();
    let keyword_name_for_ref = match peeked {
      Token::Transfer => Some("TRANSFER"),
      Token::Approve => Some("APPROVE"),
      Token::AwaitApproval => Some("AWAIT_APPROVAL"),
      Token::Notify => Some("NOTIFY"),
      Token::Escalate => Some("ESCALATE"),
      Token::Reserve => Some("RESERVE"),
      Token::Allocate => Some("ALLOCATE"),
      Token::Contract => Some("CONTRACT"),
      Token::Record => Some("RECORD"),
      _ => None,
    };
    if let Some(kw) = keyword_name_for_ref {
        // Consume the keyword token
        self.next();
        let name = kw.to_string();
        if self.peek() == &Token::Dot {
            self.next(); // dot
            let field = self.expect_ident()?;
            return Ok(ArgValue::Ref { step: name, field });
        } else {
            return Ok(ArgValue::Ident(name));
        }
    }
    match self.next() {"""
    return text.replace(old, new), True

def main():
    args = sys.argv[1:]
    repo_arg = None
    for i, a in enumerate(args):
        if a == "--repo" and i + 1 < len(args):
            repo_arg = args[i + 1]
    repo = find_repo_root(repo_arg)
    print(f"Repo: {repo}")
    parser_path = repo / "crates" / "parser" / "src" / "lib.rs"
    if not parser_path.exists():
        print(f"ERROR: {parser_path} not found")
        sys.exit(1)
    text = parser_path.read_text(encoding="utf-8")
    text, changed1 = fix_expect_ident(text)
    text, changed2 = fix_parse_arg_value(text)
    if not changed1 and not changed2:
        print("Already fixed. Nothing to do.")
        return 0
    parser_path.write_text(text, encoding="utf-8")
    print(f"FIXED {parser_path.relative_to(repo)}:")
    if changed1:
        print("  - expect_ident() now accepts TRANSFER / NOTIFY / etc. as step id / ON id")
    if changed2:
        print("  - parse_arg_value() now accepts TRANSFER.ID / NOTIFY.ID refs")
    print("")
    print("Next: cargo test -p entralith-host --test workflow_parser_replay")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
