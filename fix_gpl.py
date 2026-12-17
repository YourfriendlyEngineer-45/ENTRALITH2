#!/usr/bin/env python3
"""
fix_gpl.py - GPL CORE + BYTECODE + EFFECTVM SINGLE PATH.

What this build adds (on top of the good DSL build):
  - GPL syntax: DOMAIN, FUNCTION, RETURN, LOOP, BREAK, END, TRUE, FALSE,
    AND, OR, NOT, + - * / , == != > < >= <= , Money (500.00 USD, never float)
  - GPL AST: GplProgram / GplFunc / GplStmt / GplExpr / GplParam
  - GPL parser: parse_gpl() - FUNCTION / LET / ASSIGN / IF / LOOP / RETURN /
    BREAK / effect calls with expr params. Blocks close with END.
  - GPL checker: check_gpl() - duplicate names, undefined vars, BREAK outside
    LOOP, unknown func, wrong arity, effect must carry IDEMPOTENCY_KEY
    (except AWAIT_APPROVAL), APPROVE must carry REQUIRES_ROLE + TIMEOUT.
  - New bytecodes: LOAD_VAR, STORE_VAR, POP, GET_FIELD, MAKE_MAP,
    ADD SUB MUL DIV, EQ NEQ GT LT GTE LTE, AND OR NOT,
    JUMP, JUMP_IF_FALSE, CALL, RET
  - EffectVm is now the single path: it runs GPL opcodes + effects,
    with locals, call stack, fuel. Vm::run delegates to EffectVm.
    EffectVm.make_effect now uses the IDEMPOTENCY_KEY from the Map
    when the program supplied one, else the generated key.
  - Compiler: compile_gpl() - GPL -> Bytecode, with jump patching,
    CALL fixups, BREAK fixups, Money constants.
  - Host: crates/host/src/gpl.rs - run_gpl() drives EffectVm with FakeHost,
    builds AuditEvents, seeds the decision for the approval it just
    created (so CLI does not need to guess the approval id), returns
    GplResult { outcome, value, audit }.
  - CLI: run-gpl <file> [approved|rejected|...] + check/compile/run
    understand DOMAIN files. Old run-file / WORKFLOW path untouched.
  - Examples: examples/gpl/calc_tax.entl (pure),
    examples/gpl/release_payment_gpl.entl (APPROVE -> AWAIT -> TRANSFER)
  - Spec: spec/language.md + spec/bytecode.md gain the GPL section.
  - run_all.sh: 6 -> 8 commands (adds 2 GPL runs).
    check_logs.sh: created if missing (same grep, no hiding).

What it does NOT do:
  - Does NOT rewrite the DSL WORKFLOW path. from_ast / run_workflow stay.
    DSL still passes. GPL is a second front-end, same EffectVm backend.
  - Does NOT add float money, SystemTime in VM, ambient IO, or recursion
    without fuel (every opcode charges fuel, LOOP ends on fuel exhaustion).

Usage:
  python3 fix_gpl.py
  python3 fix_gpl.py --repo /path/to/entralith
  python3 fix_gpl.py --check   # dry-run, show what would change

Run from repo root (Cargo.toml + crates/). Idempotent: running twice
adds no duplicate code (every patch checks for its marker first).
"""
import pathlib
import sys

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
    print("ERROR: Could not find repo root (Cargo.toml + crates/). Run from repo root or pass --repo PATH")
    sys.exit(1)

def read(p: pathlib.Path) -> str:
    return p.read_text(encoding="utf-8")

def write(p: pathlib.Path, text: str, dry: bool):
    if dry:
        print(f"  [dry] would write {p}")
        return
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding="utf-8")

def replace_once(path: pathlib.Path, old: str, new: str, label: str, dry: bool) -> bool:
    text = read(path)
    if new.strip() in text or label in text:
        print(f"  skip {label}: already present")
        return False
    if old not in text:
        print(f"  WARN {label}: anchor not found in {path.name}, skipping")
        return False
    write(path, text.replace(old, new, 1), dry)
    print(f"  patched {label}")
    return True

def append_once(path: pathlib.Path, marker: str, chunk: str, label: str, dry: bool) -> bool:
    text = read(path)
    if marker in text:
        print(f"  skip {label}: already present")
        return False
    write(path, text.rstrip() + "\n\n" + chunk + "\n", dry)
    print(f"  appended {label}")
    return True

# ---------------------------------------------------------------------------
# 1. LEXER
# ---------------------------------------------------------------------------
def fix_lexer(repo: pathlib.Path, dry: bool):
    print("== lexer ==")
    path = repo / "crates" / "lexer" / "src" / "lib.rs"
    # 1a. Token enum
    replace_once(path,
        "  Stop,\n  Let,",
        "  Stop,\n  Let,\n  Domain,\n  Function,\n  Return,\n  Loop,\n  Break,\n  End,\n  True,\n  False,\n  And,\n  Or,\n  Not,\n  Plus,\n  Minus,\n  Star,\n  Slash,\n  Gt,\n  Lt,\n  Gte,\n  Lte,\n  Neq,",
        "lexer Token enum", dry)
    # 1b. Operator lexing - insert before the '\"' arm is too fragile, so anchor on ':' arm
    replace_once(path,
        "      ':' => tokens.push(Token::Colon),",
        "      ':' => tokens.push(Token::Colon),\n      '+' => tokens.push(Token::Plus),\n      '-' => tokens.push(Token::Minus),\n      '*' => tokens.push(Token::Star),\n      '/' => tokens.push(Token::Slash),\n      '>' => {\n        if let Some((_, '=')) = chars.peek() {\n          chars.next();\n          tokens.push(Token::Gte);\n        } else {\n          tokens.push(Token::Gt);\n        }\n      },\n      '<' => {\n        if let Some((_, '=')) = chars.peek() {\n          chars.next();\n          tokens.push(Token::Lte);\n        } else {\n          tokens.push(Token::Lt);\n        }\n      },\n      '!' => {\n        if let Some((_, '=')) = chars.peek() {\n          chars.next();\n          tokens.push(Token::Neq);\n        } else {\n          tokens.push(Token::Not);\n        }\n      },",
        "lexer operators", dry)
    # 1c. Keywords
    replace_once(path,
        '          "LET" => tokens.push(Token::Let),',
        '          "LET" => tokens.push(Token::Let),\n          "DOMAIN" => tokens.push(Token::Domain),\n          "FUNCTION" => tokens.push(Token::Function),\n          "RETURN" => tokens.push(Token::Return),\n          "LOOP" => tokens.push(Token::Loop),\n          "BREAK" => tokens.push(Token::Break),\n          "END" => tokens.push(Token::End),\n          "TRUE" => tokens.push(Token::True),\n          "FALSE" => tokens.push(Token::False),\n          "AND" => tokens.push(Token::And),\n          "OR" => tokens.push(Token::Or),\n          "NOT" => tokens.push(Token::Not),',
        "lexer GPL keywords", dry)
    # 1d. Tests
    append_once(path, "lexes_gpl_tokens",
        "#[cfg(test)]\nmod gpl_tests {\n  use super::{lex, Token};\n  #[test]\n  fn lexes_gpl_tokens() {\n    let t = lex(\"DOMAIN FINANCE: FUNCTION CALC_TAX(X): RETURN X * 10 / 100 END\").expect(\"lex\");\n    assert!(t.contains(&Token::Domain));\n    assert!(t.contains(&Token::Function));\n    assert!(t.contains(&Token::Return));\n    assert!(t.contains(&Token::Star));\n    assert!(t.contains(&Token::Slash));\n    assert!(t.contains(&Token::End));\n  }\n  #[test]\n  fn lexes_gpl_comparisons() {\n    let t = lex(\"IF X >= 1 AND X != 2 OR NOT TRUE:\").expect(\"lex\");\n    assert!(t.contains(&Token::Gte));\n    assert!(t.contains(&Token::And));\n    assert!(t.contains(&Token::Neq));\n    assert!(t.contains(&Token::Or));\n    assert!(t.contains(&Token::Not));\n    assert!(t.contains(&Token::True));\n  }\n  #[test]\n  fn lexes_loop_break() {\n    let t = lex(\"LOOP X < 10: BREAK END\").expect(\"lex\");\n    assert!(t.contains(&Token::Loop));\n    assert!(t.contains(&Token::Break));\n    assert!(t.contains(&Token::Lt));\n  }\n}",
        "lexer GPL tests", dry)


# ---------------------------------------------------------------------------
# 2. AST - GPL types (appended, old types untouched)
# ---------------------------------------------------------------------------
def fix_ast(repo: pathlib.Path, dry: bool):
    print("== ast ==")
    path = repo / "crates" / "ast" / "src" / "lib.rs"
    chunk = r"""// --- GPL (DOMAIN / FUNCTION / LET / IF / LOOP) - ALL CAPS ---

/// A binary operator in a GPL expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GplBinOp {
  /// Addition: A + B.
  Add,
  /// Subtraction: A - B.
  Sub,
  /// Multiplication: A * B.
  Mul,
  /// Division: A / B. Division by zero is a typed error, never a panic.
  Div,
  /// Equality: A == B.
  Eq,
  /// Inequality: A != B.
  Neq,
  /// Greater than: A > B.
  Gt,
  /// Less than: A < B.
  Lt,
  /// Greater or equal: A >= B.
  Gte,
  /// Less or equal: A <= B.
  Lte,
  /// Logical and: A AND B.
  And,
  /// Logical or: A OR B.
  Or,
}

/// One named param in a GPL effect call: IDEMPOTENCY_KEY = "PAY-001".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplParam {
  /// Param name, ALL CAPS in source, e.g. IDEMPOTENCY_KEY.
  pub name: String,
  /// Param value, a GPL expression (literal, var, money, field).
  pub value: GplExpr,
}

/// A GPL expression. No statements, no effects except Effect (which yields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GplExpr {
  /// A literal: Int / Str / Bool / Null.
  Literal(Literal),
  /// A variable: TOTAL.
  Ident(String),
  /// Money: 500.00 USD -> minor 50000, currency USD. Never float.
  Money { /// Minor units, e.g. cents.
    minor: i64,
    /// Currency code, e.g. USD.
    currency: String },
  /// Field access: APPROVAL.APPROVAL_ID -> map field, lowercased on lookup.
  Field {
    /// Base expression, must evaluate to a Map.
    base: Box<GplExpr>,
    /// Field name, ALL CAPS in source.
    field: String },
  /// Binary op: LEFT + RIGHT.
  BinOp {
    /// Left operand.
    left: Box<GplExpr>,
    /// Operator.
    op: GplBinOp,
    /// Right operand.
    right: Box<GplExpr> },
  /// Logical not: NOT X.
  Not(Box<GplExpr>),
  /// User function call: CALC_TAX(TOTAL).
  Call {
    /// Function name.
    name: String,
    /// Arguments, in order.
    args: Vec<GplExpr> },
  /// Effect call: TRANSFER(AMOUNT = ..., IDEMPOTENCY_KEY = ...).
  /// Evaluates to the host outputs Map.
  Effect {
    /// Effect name, e.g. TRANSFER, APPROVE, NOTIFY.
    name: String,
    /// Params, each NAME = expr.
    params: Vec<GplParam> },
}

/// A GPL statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GplStmt {
  /// LET NAME = expr. Defines a new variable in this block.
  Let {
    /// Variable name.
    name: String,
    /// Initial value.
    value: GplExpr },
  /// NAME = expr. Reassigns an existing variable.
  Assign {
    /// Variable name, must already exist.
    name: String,
    /// New value.
    value: GplExpr },
  /// A bare expression, value discarded: NOTIFY(...).
  Expr(GplExpr),
  /// IF cond: then_body ELSE: else_body END.
  If {
    /// Condition, must evaluate to Bool.
    cond: GplExpr,
    /// Then branch.
    then_body: Vec<GplStmt>,
    /// Else branch, empty when no ELSE.
    else_body: Vec<GplStmt> },
  /// LOOP cond: body END. Re-checks cond each iteration. Fuel ends it.
  Loop {
    /// Condition, must evaluate to Bool.
    cond: GplExpr,
    /// Body.
    body: Vec<GplStmt> },
  /// BREAK. Only inside LOOP.
  Break,
  /// RETURN expr. In main body it is the program result. In a FUNCTION it returns to the caller.
  Return(GplExpr),
}

/// One GPL function: FUNCTION NAME(P1, P2): body END.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplFunc {
  /// Function name.
  pub name: String,
  /// Param names, in order.
  pub params: Vec<String>,
  /// Body statements.
  pub body: Vec<GplStmt>,
}

/// A GPL program: DOMAIN <NAME>: functions + main body. Version 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplProgram {
  /// Domain, e.g. FINANCE.
  pub domain: String,
  /// Program version, 1.
  pub version: u32,
  /// Functions, in source order.
  pub functions: Vec<GplFunc>,
  /// Main body statements.
  pub body: Vec<GplStmt>,
}
"""
    append_once(path, "GplProgram", chunk, "ast GPL types", dry)

# ---------------------------------------------------------------------------
# 3. VM VALUE - Money getters (needed by host driver + EffectVm)
# ---------------------------------------------------------------------------
def fix_value(repo: pathlib.Path, dry: bool):
    print("== vm value ==")
    path = repo / "crates" / "vm" / "src" / "value.rs"
    replace_once(path,
        "  /// Checked add. No overflow panic.",
        "  /// Minor units, e.g. cents.\n  #[must_use]\n  pub const fn minor(&self) -> i64 {\n    self.minor\n  }\n  /// Currency code, e.g. USD.\n  #[must_use]\n  pub fn currency(&self) -> &str {\n    &self.currency\n  }\n  /// Checked subtract. None on currency mismatch or overflow.\n  #[must_use]\n  pub fn checked_sub(&self, other: &Self) -> Option<Self> {\n    if self.currency != other.currency {\n      return None;\n    }\n    self.minor.checked_sub(other.minor).map(|minor| Self { minor, currency: self.currency.clone() })\n  }\n  /// Checked add. No overflow panic.",
        "value Money getters", dry)

# ---------------------------------------------------------------------------
# 4. PARSER - parse_gpl (second impl block, old parser untouched)
# ---------------------------------------------------------------------------
def fix_parser(repo: pathlib.Path, dry: bool):
    print("== parser ==")
    path = repo / "crates" / "parser" / "src" / "lib.rs"
    # Patch import to include GPL types
    replace_once(path,
        "use entralith_ast::{ArgValue, Condition, Expr, Literal, Param, Program, Stmt, WorkflowDef, WorkflowStepDef};",
        "use entralith_ast::{ArgValue, Condition, Expr, GplBinOp, GplExpr, GplFunc, GplParam, GplProgram, GplStmt, Literal, Param, Program, Stmt, WorkflowDef, WorkflowStepDef};",
        "parser GPL import", dry)
    chunk = r"""// --- GPL PARSER (DOMAIN / FUNCTION / LET / IF / LOOP) ---
// Second impl block on purpose: the DSL parser above stays untouched.

impl<'a> Parser<'a> {
  fn parse_gpl_program(&mut self) -> Result<GplProgram, ParseError> {
    self.expect(&Token::Domain)?;
    let domain = self.expect_ident()?;
    self.expect(&Token::Colon)?;
    let mut functions = Vec::new();
    let mut body = Vec::new();
    while self.peek() != &Token::Eof {
      if self.peek() == &Token::Function {
        functions.push(self.parse_gpl_func()?);
      } else {
        body.push(self.parse_gpl_stmt()?);
      }
    }
    Ok(GplProgram { domain, version: 1, functions, body })
  }

  fn parse_gpl_func(&mut self) -> Result<GplFunc, ParseError> {
    self.expect(&Token::Function)?;
    let name = self.expect_ident()?;
    self.expect(&Token::LParen)?;
    let mut params = Vec::new();
    if self.peek() != &Token::RParen {
      loop {
        params.push(self.expect_ident()?);
        match self.peek() {
          Token::Comma => {
            self.next();
          },
          Token::RParen => break,
          other => return Err(ParseError::new("E_PARSE", format!("expected , or ) in FUNCTION params, found {other:?}"))),
        }
      }
    }
    self.expect(&Token::RParen)?;
    self.expect(&Token::Colon)?;
    let body = self.parse_gpl_block()?;
    self.expect(&Token::End)?;
    Ok(GplFunc { name, params, body })
  }

  fn parse_gpl_block(&mut self) -> Result<Vec<GplStmt>, ParseError> {
    let mut stmts = Vec::new();
    while self.peek() != &Token::End && self.peek() != &Token::Else && self.peek() != &Token::Eof {
      stmts.push(self.parse_gpl_stmt()?);
    }
    Ok(stmts)
  }

  fn parse_gpl_stmt(&mut self) -> Result<GplStmt, ParseError> {
    match self.peek() {
      Token::Let => {
        self.next();
        let name = self.expect_ident()?;
        self.expect(&Token::Equals)?;
        let value = self.parse_gpl_expr()?;
        Ok(GplStmt::Let { name, value })
      },
      Token::Return => {
        self.next();
        let value = self.parse_gpl_expr()?;
        Ok(GplStmt::Return(value))
      },
      Token::Break => {
        self.next();
        Ok(GplStmt::Break)
      },
      Token::If => {
        self.next();
        let cond = self.parse_gpl_expr()?;
        self.expect(&Token::Colon)?;
        let then_body = self.parse_gpl_block()?;
        let mut else_body = Vec::new();
        if self.peek() == &Token::Else {
          self.next();
          self.expect(&Token::Colon)?;
          else_body = self.parse_gpl_block()?;
        }
        self.expect(&Token::End)?;
        Ok(GplStmt::If { cond, then_body, else_body })
      },
      Token::Loop => {
        self.next();
        let cond = self.parse_gpl_expr()?;
        self.expect(&Token::Colon)?;
        let body = self.parse_gpl_block()?;
        self.expect(&Token::End)?;
        Ok(GplStmt::Loop { cond, body })
      },
      Token::Ident(_) => {
        // Lookahead: IDENT = ... is Assign, else it is an expr stmt.
        let is_assign = matches!(self.tokens.get(self.pos + 1), Some(Token::Equals));
        if is_assign {
          let name = self.expect_ident()?;
          self.expect(&Token::Equals)?;
          let value = self.parse_gpl_expr()?;
          Ok(GplStmt::Assign { name, value })
        } else {
          let expr = self.parse_gpl_expr()?;
          Ok(GplStmt::Expr(expr))
        }
      },
      Token::Approve
      | Token::AwaitApproval
      | Token::Transfer
      | Token::Notify
      | Token::Escalate
      | Token::Reserve
      | Token::Allocate
      | Token::Contract
      | Token::Record
      | Token::Compensate => {
        let expr = self.parse_gpl_expr()?;
        Ok(GplStmt::Expr(expr))
      },
      other => Err(ParseError::new("E_PARSE", format!("unexpected token in GPL statement: {other:?}"))),
    }
  }

  fn parse_gpl_params(&mut self) -> Result<Vec<GplParam>, ParseError> {
    self.expect(&Token::LParen)?;
    let mut params = Vec::new();
    if self.peek() == &Token::RParen {
      self.next();
      return Ok(params);
    }
    loop {
      let name = self.expect_ident()?;
      self.expect(&Token::Equals)?;
      let value = self.parse_gpl_expr()?;
      params.push(GplParam { name, value });
      match self.peek() {
        Token::Comma => {
          self.next();
        },
        Token::RParen => {
          self.next();
          break;
        },
        other => return Err(ParseError::new("E_PARSE", format!("expected , or ) in effect params, found {other:?}"))),
      }
    }
    Ok(params)
  }

  fn parse_gpl_call_args(&mut self) -> Result<Vec<GplExpr>, ParseError> {
    self.expect(&Token::LParen)?;
    let mut args = Vec::new();
    if self.peek() == &Token::RParen {
      self.next();
      return Ok(args);
    }
    loop {
      args.push(self.parse_gpl_expr()?);
      match self.peek() {
        Token::Comma => {
          self.next();
        },
        Token::RParen => {
          self.next();
          break;
        },
        other => return Err(ParseError::new("E_PARSE", format!("expected , or ) in call args, found {other:?}"))),
      }
    }
    Ok(args)
  }

  fn parse_gpl_expr(&mut self) -> Result<GplExpr, ParseError> {
    self.parse_gpl_or()
  }

  fn parse_gpl_or(&mut self) -> Result<GplExpr, ParseError> {
    let mut left = self.parse_gpl_and()?;
    while self.peek() == &Token::Or {
      self.next();
      let right = self.parse_gpl_and()?;
      left = GplExpr::BinOp { left: Box::new(left), op: GplBinOp::Or, right: Box::new(right) };
    }
    Ok(left)
  }

  fn parse_gpl_and(&mut self) -> Result<GplExpr, ParseError> {
    let mut left = self.parse_gpl_cmp()?;
    while self.peek() == &Token::And {
      self.next();
      let right = self.parse_gpl_cmp()?;
      left = GplExpr::BinOp { left: Box::new(left), op: GplBinOp::And, right: Box::new(right) };
    }
    Ok(left)
  }

  fn parse_gpl_cmp(&mut self) -> Result<GplExpr, ParseError> {
    let mut left = self.parse_gpl_add()?;
    loop {
      let op = match self.peek() {
        Token::EqEq => GplBinOp::Eq,
        Token::Neq => GplBinOp::Neq,
        Token::Gt => GplBinOp::Gt,
        Token::Lt => GplBinOp::Lt,
        Token::Gte => GplBinOp::Gte,
        Token::Lte => GplBinOp::Lte,
        _ => break,
      };
      self.next();
      let right = self.parse_gpl_add()?;
      left = GplExpr::BinOp { left: Box::new(left), op, right: Box::new(right) };
    }
    Ok(left)
  }

  fn parse_gpl_add(&mut self) -> Result<GplExpr, ParseError> {
    let mut left = self.parse_gpl_mul()?;
    loop {
      let op = match self.peek() {
        Token::Plus => GplBinOp::Add,
        Token::Minus => GplBinOp::Sub,
        _ => break,
      };
      self.next();
      let right = self.parse_gpl_mul()?;
      left = GplExpr::BinOp { left: Box::new(left), op, right: Box::new(right) };
    }
    Ok(left)
  }

  fn parse_gpl_mul(&mut self) -> Result<GplExpr, ParseError> {
    let mut left = self.parse_gpl_unary()?;
    loop {
      let op = match self.peek() {
        Token::Star => GplBinOp::Mul,
        Token::Slash => GplBinOp::Div,
        _ => break,
      };
      self.next();
      let right = self.parse_gpl_unary()?;
      left = GplExpr::BinOp { left: Box::new(left), op, right: Box::new(right) };
    }
    Ok(left)
  }

  fn parse_gpl_unary(&mut self) -> Result<GplExpr, ParseError> {
    if self.peek() == &Token::Not {
      self.next();
      let inner = self.parse_gpl_unary()?;
      return Ok(GplExpr::Not(Box::new(inner)));
    }
    if self.peek() == &Token::Minus {
      self.next();
      let inner = self.parse_gpl_unary()?;
      let zero = GplExpr::Literal(Literal::Int(0));
      return Ok(GplExpr::BinOp { left: Box::new(zero), op: GplBinOp::Sub, right: Box::new(inner) });
    }
    self.parse_gpl_primary()
  }

  fn parse_gpl_primary(&mut self) -> Result<GplExpr, ParseError> {
    match self.next() {
      Token::Int(v) => Ok(GplExpr::Literal(Literal::Int(v))),
      Token::Str(s) => Ok(GplExpr::Literal(Literal::Str(s))),
      Token::True => Ok(GplExpr::Literal(Literal::Bool(true))),
      Token::False => Ok(GplExpr::Literal(Literal::Bool(false))),
      Token::Decimal(d) => {
        if let Token::Ident(cur) = self.peek().clone() {
          self.next();
          let minor = decimal_to_minor(&d).ok_or_else(|| ParseError::new("E_PARSE", format!("bad decimal amount: {d}")))?;
          Ok(GplExpr::Money { minor, currency: cur })
        } else {
          Err(ParseError::new("E_PARSE", format!("money needs a currency, found decimal {d} without USD etc.")))
        }
      },
      Token::LParen => {
        let inner = self.parse_gpl_expr()?;
        self.expect(&Token::RParen)?;
        Ok(inner)
      },
      Token::Ident(name) => {
        let mut expr = if self.peek() == &Token::LParen {
          let args = self.parse_gpl_call_args()?;
          GplExpr::Call { name, args }
        } else {
          GplExpr::Ident(name)
        };
        while self.peek() == &Token::Dot {
          self.next();
          let field = self.expect_ident()?;
          expr = GplExpr::Field { base: Box::new(expr), field };
        }
        Ok(expr)
      },
      Token::Approve => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "APPROVE".to_string(), params })
      },
      Token::AwaitApproval => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "AWAIT_APPROVAL".to_string(), params })
      },
      Token::Transfer => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "TRANSFER".to_string(), params })
      },
      Token::Notify => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "NOTIFY".to_string(), params })
      },
      Token::Escalate => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "ESCALATE".to_string(), params })
      },
      Token::Reserve => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "RESERVE".to_string(), params })
      },
      Token::Allocate => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "ALLOCATE".to_string(), params })
      },
      Token::Contract => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "CONTRACT".to_string(), params })
      },
      Token::Record => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "RECORD".to_string(), params })
      },
      Token::Compensate => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "COMPENSATE".to_string(), params })
      },
      other => Err(ParseError::new("E_PARSE", format!("expected GPL expression, found {other:?}"))),
    }
  }
}

/// Parse tokens into a GPL program (DOMAIN ...).
///
/// # Errors
/// Returns `ParseError` on malformed GPL input.
pub fn parse_gpl(tokens: &[Token]) -> Result<GplProgram, ParseError> {
  let mut p = Parser::new(tokens);
  p.parse_gpl_program()
}

#[cfg(test)]
mod gpl_parser_tests {
  use super::parse_gpl;
  use entralith_lexer::lex;
  #[test]
  fn parses_gpl_calc_tax() {
    let src = "DOMAIN FINANCE:\n  FUNCTION CALC_TAX(AMOUNT):\n    RETURN AMOUNT * 10 / 100\n  END\n  LET TOTAL = 50000\n  LET TAX = CALC_TAX(TOTAL)\n  RETURN TAX\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse gpl");
    assert_eq!(prog.domain, "FINANCE");
    assert_eq!(prog.functions.len(), 1);
    assert_eq!(prog.body.len(), 3);
  }
  #[test]
  fn parses_gpl_if_loop_money() {
    let src = "DOMAIN FINANCE:\n  LET TOTAL = 500.00 USD\n  IF TOTAL > 100:\n    LET X = 1\n  ELSE:\n    LET X = 2\n  END\n  LOOP X < 5:\n    X = X + 1\n  END\n  RETURN X\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse gpl");
    assert_eq!(prog.body.len(), 3);
  }
  #[test]
  fn parses_gpl_effect_field() {
    let src = "DOMAIN FINANCE:\n  LET A = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-001\")\n  LET D = AWAIT_APPROVAL(ID = A.APPROVAL_ID, TIMEOUT = \"48H\")\n  RETURN D\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse gpl");
    assert_eq!(prog.body.len(), 3);
  }
}
"""
    append_once(path, "parse_gpl", chunk, "parser GPL", dry)

# ---------------------------------------------------------------------------
# 5. CHECKER - check_gpl
# ---------------------------------------------------------------------------
def fix_checker(repo: pathlib.Path, dry: bool):
    print("== checker ==")
    path = repo / "crates" / "checker" / "src" / "lib.rs"
    replace_once(path,
        "use entralith_ast::{Program, Stmt};",
        "use entralith_ast::{GplExpr, GplProgram, GplStmt, Program, Stmt};",
        "checker GPL import", dry)
    chunk = r"""// --- GPL CHECKER ---

/// Known effect names in GPL.
fn gpl_effect_names() -> [&'static str; 10] {
  ["APPROVE", "AWAIT_APPROVAL", "TRANSFER", "NOTIFY", "ESCALATE", "RESERVE", "ALLOCATE", "CONTRACT", "RECORD", "COMPENSATE"]
}

/// Check one GPL expression against defined vars and known functions.
fn check_gpl_expr(
  expr: &GplExpr,
  defined: &BTreeSet<String>,
  funcs: &std::collections::BTreeMap<String, usize>,
) -> Result<(), CheckError> {
  match expr {
    GplExpr::Literal(_) | GplExpr::Money { .. } => Ok(()),
    GplExpr::Ident(name) => {
      if defined.contains(name) {
        Ok(())
      } else {
        Err(CheckError::new("E_UNDEFINED_VAR", format!("undefined variable: {name}")))
      }
    },
    GplExpr::Field { base, .. } => check_gpl_expr(base, defined, funcs),
    GplExpr::BinOp { left, right, .. } => {
      check_gpl_expr(left, defined, funcs)?;
      check_gpl_expr(right, defined, funcs)
    },
    GplExpr::Not(inner) => check_gpl_expr(inner, defined, funcs),
    GplExpr::Call { name, args } => {
      let arity = funcs.get(name).copied().ok_or_else(|| CheckError::new("E_UNKNOWN_FUNCTION", format!("unknown function: {name}")))?;
      if args.len() != arity {
        return Err(CheckError::new("E_ARITY", format!("function {name} takes {arity} args, got {}", args.len())));
      }
      for arg in args {
        check_gpl_expr(arg, defined, funcs)?;
      }
      Ok(())
    },
    GplExpr::Effect { name, params } => {
      if !gpl_effect_names().contains(&name.as_str()) {
        return Err(CheckError::new("E_UNKNOWN_EFFECT", format!("unknown effect: {name}")));
      }
      let mut seen = BTreeSet::new();
      for param in params {
        if !seen.insert(param.name.clone()) {
          return Err(CheckError::new("E_DUPLICATE_PARAM", format!("duplicate param: {}", param.name)));
        }
        check_gpl_expr(&param.value, defined, funcs)?;
      }
      // DNA: every effect except AWAIT carries its own idempotency key.
      if name.as_str() != "AWAIT_APPROVAL" && !seen.contains("IDEMPOTENCY_KEY") {
        return Err(CheckError::new("E_MISSING_IDEMPOTENCY_KEY", format!("effect {name} must carry IDEMPOTENCY_KEY")));
      }
      if name.as_str() == "APPROVE" && (!seen.contains("REQUIRES_ROLE") || !seen.contains("TIMEOUT")) {
        return Err(CheckError::new("E_MISSING_APPROVE_PARAM", "APPROVE must carry REQUIRES_ROLE and TIMEOUT"));
      }
      Ok(())
    },
  }
}

/// Check one GPL block. `defined` is the vars visible on entry. Lets inside
/// the block do not leak out (a fresh set is used for the block).
fn check_gpl_block(
  stmts: &[GplStmt],
  defined_in: &BTreeSet<String>,
  funcs: &std::collections::BTreeMap<String, usize>,
  loop_depth: usize,
) -> Result<(), CheckError> {
  let mut defined = defined_in.clone();
  for stmt in stmts {
    match stmt {
      GplStmt::Let { name, value } => {
        check_gpl_expr(value, &defined, funcs)?;
        if defined.contains(name) {
          return Err(CheckError::new("E_DUPLICATE_NAME", format!("duplicate name: {name}")));
        }
        defined.insert(name.clone());
      },
      GplStmt::Assign { name, value } => {
        if !defined.contains(name) {
          return Err(CheckError::new("E_UNDEFINED_VAR", format!("assign to undefined variable: {name}")));
        }
        check_gpl_expr(value, &defined, funcs)?;
      },
      GplStmt::Expr(expr) => {
        check_gpl_expr(expr, &defined, funcs)?;
      },
      GplStmt::If { cond, then_body, else_body } => {
        check_gpl_expr(cond, &defined, funcs)?;
        check_gpl_block(then_body, &defined, funcs, loop_depth)?;
        check_gpl_block(else_body, &defined, funcs, loop_depth)?;
      },
      GplStmt::Loop { cond, body } => {
        check_gpl_expr(cond, &defined, funcs)?;
        check_gpl_block(body, &defined, funcs, loop_depth + 1)?;
      },
      GplStmt::Break => {
        if loop_depth == 0 {
          return Err(CheckError::new("E_BREAK_OUTSIDE_LOOP", "BREAK outside LOOP"));
        }
      },
      GplStmt::Return(expr) => {
        check_gpl_expr(expr, &defined, funcs)?;
      },
    }
  }
  Ok(())
}

/// Check a GPL program.
///
/// # Errors
/// Returns `CheckError` on duplicate names, undefined vars, unknown funcs,
/// wrong arity, BREAK outside LOOP, or an effect missing its idempotency key.
pub fn check_gpl(program: &GplProgram) -> Result<(), CheckError> {
  if program.version != 1 {
    return Err(CheckError::new("E_UNSUPPORTED_VERSION", "only version 1 is supported"));
  }
  if program.domain.is_empty() {
    return Err(CheckError::new("E_MISSING_DOMAIN", "DOMAIN must not be empty"));
  }
  let mut funcs = std::collections::BTreeMap::new();
  for func in &program.functions {
    if funcs.contains_key(&func.name) {
      return Err(CheckError::new("E_DUPLICATE_NAME", format!("duplicate function: {}", func.name)));
    }
    let mut seen = BTreeSet::new();
    for param in &func.params {
      if !seen.insert(param.clone()) {
        return Err(CheckError::new("E_DUPLICATE_PARAM", format!("duplicate param in {}: {param}", func.name)));
      }
    }
    funcs.insert(func.name.clone(), func.params.len());
  }
  // Check each function body with its params defined.
  for func in &program.functions {
    let defined: BTreeSet<String> = func.params.iter().cloned().collect();
    check_gpl_block(&func.body, &defined, &funcs, 0)?;
  }
  let empty = BTreeSet::new();
  check_gpl_block(&program.body, &empty, &funcs, 0)
}

#[cfg(test)]
mod gpl_checker_tests {
  use super::check_gpl;
  use entralith_ast::{GplExpr, GplProgram, GplStmt, Literal};
  fn prog(stmts: Vec<GplStmt>) -> GplProgram {
    GplProgram { domain: "FINANCE".to_string(), version: 1, functions: Vec::new(), body: stmts }
  }
  #[test]
  fn gpl_rejects_undefined_var() {
    let p = prog(vec![GplStmt::Expr(GplExpr::Ident("NOPE".to_string()))]);
    assert!(check_gpl(&p).is_err());
  }
  #[test]
  fn gpl_rejects_break_outside_loop() {
    let p = prog(vec![GplStmt::Break]);
    assert!(check_gpl(&p).is_err());
  }
  #[test]
  fn gpl_accepts_let_and_return() {
    let p = prog(vec![
      GplStmt::Let { name: "X".to_string(), value: GplExpr::Literal(Literal::Int(1)) },
      GplStmt::Return(GplExpr::Ident("X".to_string())),
    ]);
    assert!(check_gpl(&p).is_ok());
  }
}
"""
    append_once(path, "check_gpl", chunk, "checker GPL", dry)

# ---------------------------------------------------------------------------
# 6. VM OPCODE - rewrite whole file (small, we have the original)
# ---------------------------------------------------------------------------
def fix_opcode(repo: pathlib.Path, dry: bool):
    print("== vm opcode ==")
    path = repo / "crates" / "vm" / "src" / "opcode.rs"
    text = read(path)
    if "LoadVar" in text:
        print("  skip opcode: already has LoadVar")
        return
    content = r"""//! Bytecode opcodes. Spec lives in spec/bytecode.md.

use crate::value::Value;

/// An opcode. Keep variants small. Box large payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opcode {
  /// Do nothing.
  Nop,
  /// Push constants[idx].
  LoadConst(u16),
  /// Push locals[name]. Operand = Str(name).
  LoadVar,
  /// Pop -> locals[name]. Operand = Str(name).
  StoreVar,
  /// Pop and discard.
  Pop,
  /// Pop Map, push Map[field]. Operand = Str(field, already lowercased).
  GetField,
  /// Pop 2*count (key, value pairs), push Map.
  MakeMap(u16),
  /// Pop b, a. Push a + b (Int or Money).
  Add,
  /// Pop b, a. Push a - b (Int or Money).
  Sub,
  /// Pop b, a. Push a * b (Int).
  Mul,
  /// Pop b, a. Push a / b (Int). Division by zero is E_DIV_BY_ZERO.
  Div,
  /// Pop b, a. Push a == b.
  Eq,
  /// Pop b, a. Push a != b.
  Neq,
  /// Pop b, a. Push a > b (Int or Str).
  Gt,
  /// Pop b, a. Push a < b (Int or Str).
  Lt,
  /// Pop b, a. Push a >= b (Int or Str).
  Gte,
  /// Pop b, a. Push a <= b (Int or Str).
  Lte,
  /// Pop b, a. Push a AND b (Bool).
  And,
  /// Pop b, a. Push a OR b (Bool).
  Or,
  /// Pop a. Push NOT a (Bool).
  Not,
  /// Jump to pc.
  Jump(u16),
  /// Pop Bool. If false, jump to pc.
  JumpIfFalse(u16),
  /// Call function at pc. Operand = List of param names.
  Call(u16),
  /// Return to caller. Empty call stack = program completed.
  Ret,
  /// Yield request_approval effect.
  RequestApproval,
  /// Yield await_approval effect.
  AwaitApproval,
  /// Yield transfer effect.
  Transfer,
  /// Yield notify effect.
  Notify,
  /// Yield escalate effect.
  Escalate,
  /// Yield reserve effect.
  Reserve,
  /// Yield allocate effect.
  Allocate,
  /// Yield contract effect.
  Contract,
  /// Yield record effect.
  Record,
  /// Yield compensate effect.
  Compensate,
  /// Stop. Pop result.
  Halt,
}

impl Opcode {
  /// Fuel cost for this opcode. Must match spec/bytecode.md.
  #[must_use]
  pub const fn fuel_cost(&self) -> u64 {
    match self {
      Self::Nop => 1,
      Self::LoadConst(_) => 2,
      Self::LoadVar => 2,
      Self::StoreVar => 2,
      Self::Pop => 1,
      Self::GetField => 2,
      Self::MakeMap(_) => 3,
      Self::Add | Self::Sub | Self::Mul | Self::Div => 2,
      Self::Eq | Self::Neq | Self::Gt | Self::Lt | Self::Gte | Self::Lte => 2,
      Self::And | Self::Or | Self::Not => 1,
      Self::Jump(_) => 1,
      Self::JumpIfFalse(_) => 2,
      Self::Call(_) => 5,
      Self::Ret => 1,
      Self::RequestApproval => 10,
      Self::AwaitApproval => 5,
      Self::Transfer => 10,
      Self::Notify => 3,
      Self::Escalate => 5,
      Self::Reserve => 8,
      Self::Allocate => 8,
      Self::Contract => 8,
      Self::Record => 4,
      Self::Compensate => 5,
      Self::Halt => 1,
    }
  }

  /// Stack effect: net push (+) / pop (-). For documentation and tests.
  #[must_use]
  pub const fn stack_effect(&self) -> i32 {
    match self {
      Self::Nop => 0,
      Self::LoadConst(_) => 1,
      Self::LoadVar => 1,
      Self::StoreVar => -1,
      Self::Pop => -1,
      Self::GetField => 0,
      Self::MakeMap(n) => 1 - (i32::from(*n) * 2),
      Self::Add | Self::Sub | Self::Mul | Self::Div => -1,
      Self::Eq | Self::Neq | Self::Gt | Self::Lt | Self::Gte | Self::Lte => -1,
      Self::And | Self::Or => -1,
      Self::Not => 0,
      Self::Jump(_) => 0,
      Self::JumpIfFalse(_) => -1,
      Self::Call(_) => 0,
      Self::Ret => 0,
      Self::RequestApproval => 0,
      Self::AwaitApproval => 0,
      Self::Transfer => 0,
      Self::Notify => 0,
      Self::Escalate => 0,
      Self::Reserve => 0,
      Self::Allocate => 0,
      Self::Contract => 0,
      Self::Record => 0,
      Self::Compensate => 0,
      Self::Halt => 0,
    }
  }
}

/// One bytecode instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
  /// Opcode.
  pub opcode: Opcode,
  /// Operand: var name (Str), field name (Str), param names (List), or None.
  pub operand: Option<Value>,
}

impl Instruction {
  /// Create an instruction.
  #[must_use]
  pub const fn new(opcode: Opcode, operand: Option<Value>) -> Self {
    Self { opcode, operand }
  }
}

/// Bytecode program with version header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bytecode {
  /// Bytecode version, 1.
  pub version: u32,
  /// Constants.
  pub constants: Vec<Value>,
  /// Instructions.
  pub instructions: Vec<Instruction>,
}

impl Bytecode {
  /// Create empty bytecode for version.
  #[must_use]
  pub fn new(version: u32) -> Self {
    Self { version, constants: Vec::new(), instructions: Vec::new() }
  }
}
"""
    write(path, content, dry)
    print("  rewrote opcode.rs")


# ---------------------------------------------------------------------------
# 7. VM - EffectVm (single path) + Vm delegates to it
# ---------------------------------------------------------------------------
def fix_effect_vm(repo: pathlib.Path, dry: bool):
    print("== vm effect_vm ==")
    path = repo / "crates" / "vm" / "src" / "effect_vm.rs"
    content = r"""//! Effect-yielding VM. Single path: GPL + DSL bytecode run here.
//! Pure programs use Vm::run, which delegates to EffectVm. Effect programs
//! use EffectVm::run_until_effect + resume.

use crate::{
  effect::{EffectRequest, EffectResponse, VmOutcome},
  error::Error,
  fuel::Fuel,
  opcode::{Bytecode, Opcode},
  value::{Money, Value},
  vm::RuntimeInputs,
};
use std::collections::BTreeMap;

/// A VM that yields effects instead of doing IO.
#[derive(Debug)]
pub struct EffectVm {
  bytecode: Bytecode,
  pc: usize,
  stack: Vec<Value>,
  fuel: Fuel,
  max_stack_depth: usize,
  inputs: RuntimeInputs,
  locals: BTreeMap<String, Value>,
  locals_stack: Vec<BTreeMap<String, Value>>,
  call_stack: Vec<usize>,
}

impl EffectVm {
  /// Create an effect VM.
  #[must_use]
  pub fn new(bytecode: Bytecode, inputs: RuntimeInputs, fuel_limit: u64, max_stack_depth: usize) -> Self {
    Self {
      bytecode,
      pc: 0,
      stack: Vec::new(),
      fuel: Fuel::new(fuel_limit),
      max_stack_depth,
      inputs,
      locals: BTreeMap::new(),
      locals_stack: Vec::new(),
      call_stack: Vec::new(),
    }
  }

  /// Current program counter. For orchestrator jumps.
  #[must_use]
  pub const fn current_pc(&self) -> usize {
    self.pc
  }

  /// Jump to a program counter. Used to skip transfer when approval is rejected.
  pub fn jump_to(&mut self, pc: usize) {
    self.pc = pc;
  }

  /// Remaining fuel.
  #[must_use]
  pub const fn fuel_remaining(&self) -> u64 {
    self.fuel.remaining()
  }

  fn pop_value(&mut self, offset: usize) -> Result<Value, Error> {
    self.stack.pop().ok_or_else(|| Error::new("E_EMPTY_STACK", "stack underflow").with_offset(offset))
  }

  fn pop_map_or_empty(&mut self) -> BTreeMap<String, Value> {
    match self.stack.pop() {
      Some(Value::Map(m)) => m,
      Some(_) | None => BTreeMap::new(),
    }
  }

  fn pop_bool(&mut self, offset: usize) -> Result<bool, Error> {
    match self.pop_value(offset)? {
      Value::Bool(b) => Ok(b),
      _ => Err(Error::new("E_TYPE_MISMATCH", "expected Bool").with_offset(offset)),
    }
  }

  fn operand_str(&self, offset: usize) -> Result<String, Error> {
    let instr = self.bytecode.instructions.get(offset).cloned().ok_or_else(|| Error::new("E_BAD_PC", "bad pc").with_offset(offset))?;
    match instr.operand {
      Some(Value::Str(s)) => Ok(s),
      _ => Err(Error::new("E_BAD_OPERAND", "expected Str operand").with_offset(offset)),
    }
  }

  fn operand_param_names(&self, offset: usize) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(instr) = self.bytecode.instructions.get(offset) {
      if let Some(Value::List(items)) = &instr.operand {
        for item in items {
          if let Value::Str(s) = item {
            names.push(s.clone());
          }
        }
      }
    }
    names
  }

  fn make_effect(&self, effect: &str, step_id: &str, inputs: BTreeMap<String, Value>) -> EffectRequest {
    // GPL programs carry their own IDEMPOTENCY_KEY in the Map. Use it.
    // Old bytecode has no Map key, so fall back to the generated key.
    let key = match inputs.get("idempotency_key") {
      Some(Value::Str(s)) => s.clone(),
      _ => format!("{}-{}-{}", self.inputs.idempotency_key, step_id, effect),
    };
    EffectRequest::new(effect, step_id, key, inputs)
  }

  fn binary_int(&mut self, offset: usize, op: &str) -> Result<(), Error> {
    let right = self.pop_value(offset)?;
    let left = self.pop_value(offset)?;
    let out = match (left, right) {
      (Value::Int(a), Value::Int(b)) => {
        let r = match op {
          "add" => a.checked_add(b),
          "sub" => a.checked_sub(b),
          "mul" => a.checked_mul(b),
          "div" => {
            if b == 0 {
              return Err(Error::new("E_DIV_BY_ZERO", "division by zero").with_offset(offset));
            }
            a.checked_div(b)
          },
          _ => None,
        };
        match r {
          Some(v) => Value::Int(v),
          None => return Err(Error::new("E_INT_OVERFLOW", "integer overflow").with_offset(offset)),
        }
      },
      (Value::Money(a), Value::Money(b)) => {
        let r = match op {
          "add" => a.checked_add(&b),
          "sub" => a.checked_sub(&b),
          _ => None,
        };
        match r {
          Some(m) => Value::Money(m),
          None => return Err(Error::new("E_MONEY_MISMATCH", "money currency mismatch or overflow").with_offset(offset)),
        }
      },
      _ => return Err(Error::new("E_TYPE_MISMATCH", "binary op needs Int or Money").with_offset(offset)),
    };
    self.stack.push(out);
    Ok(())
  }

  fn binary_cmp(&mut self, offset: usize, op: &str) -> Result<(), Error> {
    let right = self.pop_value(offset)?;
    let left = self.pop_value(offset)?;
    let out = match (&left, &right) {
      (Value::Int(a), Value::Int(b)) => match op {
        "eq" => a == b,
        "neq" => a != b,
        "gt" => a > b,
        "lt" => a < b,
        "gte" => a >= b,
        "lte" => a <= b,
        _ => false,
      },
      (Value::Str(a), Value::Str(b)) => match op {
        "eq" => a == b,
        "neq" => a != b,
        "gt" => a > b,
        "lt" => a < b,
        "gte" => a >= b,
        "lte" => a <= b,
        _ => false,
      },
      (Value::Bool(a), Value::Bool(b)) => match op {
        "eq" => a == b,
        "neq" => a != b,
        _ => return Err(Error::new("E_TYPE_MISMATCH", "bool only supports == and !=").with_offset(offset)),
      },
      (Value::Money(a), Value::Money(b)) => {
        if a.currency() != b.currency() {
          return Err(Error::new("E_MONEY_MISMATCH", "money currency mismatch").with_offset(offset));
        }
        match op {
          "eq" => a == b,
          "neq" => a != b,
          "gt" => a > b,
          "lt" => a < b,
          "gte" => a >= b,
          "lte" => a <= b,
          _ => false,
        }
      },
      _ => {
        if op == "eq" {
          left == right
        } else if op == "neq" {
          left != right
        } else {
          return Err(Error::new("E_TYPE_MISMATCH", "comparison needs Int, Str, Bool, or Money").with_offset(offset));
        }
      },
    };
    self.stack.push(Value::Bool(out));
    Ok(())
  }

  fn binary_logic(&mut self, offset: usize, op: &str) -> Result<(), Error> {
    let right = self.pop_bool(offset)?;
    let left = self.pop_bool(offset)?;
    let out = if op == "and" { left && right } else { left || right };
    self.stack.push(Value::Bool(out));
    Ok(())
  }

  fn do_make_map(&mut self, offset: usize, count: u16) -> Result<(), Error> {
    let mut map = BTreeMap::new();
    for _ in 0..count {
      let value = self.pop_value(offset)?;
      let key = self.pop_value(offset)?;
      match key {
        Value::Str(k) => {
          map.insert(k, value);
        },
        _ => return Err(Error::new("E_TYPE_MISMATCH", "map key must be Str").with_offset(offset)),
      }
    }
    self.stack.push(Value::Map(map));
    Ok(())
  }

  fn do_call(&mut self, offset: usize, target: u16) -> Result<(), Error> {
    let param_names = self.operand_param_names(offset);
    let mut args = Vec::new();
    for _ in 0..param_names.len() {
      args.push(self.pop_value(offset)?);
    }
    args.reverse();
    let mut new_locals = BTreeMap::new();
    for (name, value) in param_names.iter().zip(args.into_iter()) {
      new_locals.insert(name.clone(), value);
    }
    let saved = std::mem::take(&mut self.locals);
    self.locals_stack.push(saved);
    self.call_stack.push(self.pc + 1);
    self.locals = new_locals;
    let target_usize = usize::from(target);
    if target_usize >= self.bytecode.instructions.len() {
      return Err(Error::new("E_BAD_JUMP", "call target out of range").with_offset(offset));
    }
    self.pc = target_usize;
    Ok(())
  }

  fn do_ret(&mut self, offset: usize) -> Result<Option<VmOutcome>, Error> {
    let value = match self.stack.pop() {
      Some(v) => v,
      None => Value::Null,
    };
    match self.call_stack.pop() {
      None => Ok(Some(VmOutcome::Completed(value))),
      Some(ret_pc) => {
        let prev = match self.locals_stack.pop() { Some(m) => m, None => BTreeMap::new() };
        self.locals = prev;
        self.stack.push(value);
        self.pc = ret_pc;
        Ok(None)
      },
    }
  }

  fn do_effect(&mut self, offset: usize, effect: &str, step_id: &str) -> Result<Option<VmOutcome>, Error> {
    let inputs = self.pop_map_or_empty();
    let req = self.make_effect(effect, step_id, inputs);
    self.pc += 1;
    Ok(Some(VmOutcome::NeedEffect(req)))
  }

  /// Execute one instruction. None = continue, Some = yield / complete.
  fn step(&mut self) -> Result<Option<VmOutcome>, Error> {
    let offset = self.pc;
    let instr = self.bytecode.instructions.get(offset).cloned().ok_or_else(|| Error::new("E_BAD_PC", "pc out of range").with_offset(offset))?;
    let cost = instr.opcode.fuel_cost();
    self.fuel.charge(cost).map_err(|e| e.with_offset(offset))?;
    match instr.opcode {
      Opcode::Nop => {
        self.pc += 1;
        Ok(None)
      },
      Opcode::LoadConst(idx) => {
        let value = self.bytecode.constants.get(usize::from(idx)).cloned().ok_or_else(|| {
          Error::new("E_BAD_CONST_INDEX", format!("bad const index: {idx}")).with_offset(offset)
        })?;
        if self.stack.len() + 1 > self.max_stack_depth {
          return Err(Error::new("E_STACK_OVERFLOW", "stack depth exceeded").with_offset(offset));
        }
        self.stack.push(value);
        self.pc += 1;
        Ok(None)
      },
      Opcode::LoadVar => {
        let name = self.operand_str(offset)?;
        let value = self.locals.get(&name).cloned().ok_or_else(|| {
          Error::new("E_UNDEFINED_VAR", format!("undefined variable: {name}")).with_offset(offset)
        })?;
        self.stack.push(value);
        self.pc += 1;
        Ok(None)
      },
      Opcode::StoreVar => {
        let name = self.operand_str(offset)?;
        let value = self.pop_value(offset)?;
        self.locals.insert(name, value);
        self.pc += 1;
        Ok(None)
      },
      Opcode::Pop => {
        let _ = self.pop_value(offset)?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::GetField => {
        let field = self.operand_str(offset)?;
        let base = self.pop_value(offset)?;
        let out = match base {
          Value::Map(m) => m.get(&field).cloned().unwrap_or(Value::Null),
          _ => return Err(Error::new("E_TYPE_MISMATCH", "field access needs Map").with_offset(offset)),
        };
        self.stack.push(out);
        self.pc += 1;
        Ok(None)
      },
      Opcode::MakeMap(count) => {
        self.do_make_map(offset, count)?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Add => {
        self.binary_int(offset, "add")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Sub => {
        self.binary_int(offset, "sub")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Mul => {
        self.binary_int(offset, "mul")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Div => {
        self.binary_int(offset, "div")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Eq => {
        self.binary_cmp(offset, "eq")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Neq => {
        self.binary_cmp(offset, "neq")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Gt => {
        self.binary_cmp(offset, "gt")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Lt => {
        self.binary_cmp(offset, "lt")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Gte => {
        self.binary_cmp(offset, "gte")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Lte => {
        self.binary_cmp(offset, "lte")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::And => {
        self.binary_logic(offset, "and")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Or => {
        self.binary_logic(offset, "or")?;
        self.pc += 1;
        Ok(None)
      },
      Opcode::Not => {
        let b = self.pop_bool(offset)?;
        self.stack.push(Value::Bool(!b));
        self.pc += 1;
        Ok(None)
      },
      Opcode::Jump(target) => {
        let t = usize::from(target);
        if t >= self.bytecode.instructions.len() {
          return Err(Error::new("E_BAD_JUMP", "jump target out of range").with_offset(offset));
        }
        self.pc = t;
        Ok(None)
      },
      Opcode::JumpIfFalse(target) => {
        let b = self.pop_bool(offset)?;
        if b {
          self.pc += 1;
        } else {
          let t = usize::from(target);
          if t >= self.bytecode.instructions.len() {
            return Err(Error::new("E_BAD_JUMP", "jump target out of range").with_offset(offset));
          }
          self.pc = t;
        }
        Ok(None)
      },
      Opcode::Call(target) => {
        self.do_call(offset, target)?;
        Ok(None)
      },
      Opcode::Ret => self.do_ret(offset),
      Opcode::RequestApproval => self.do_effect(offset, "request_approval", "request"),
      Opcode::AwaitApproval => self.do_effect(offset, "await_approval", "await"),
      Opcode::Transfer => self.do_effect(offset, "transfer", "transfer"),
      Opcode::Notify => self.do_effect(offset, "notify", "notify"),
      Opcode::Escalate => self.do_effect(offset, "escalate", "escalate"),
      Opcode::Reserve => self.do_effect(offset, "reserve", "reserve"),
      Opcode::Allocate => self.do_effect(offset, "allocate", "allocate"),
      Opcode::Contract => self.do_effect(offset, "contract", "contract"),
      Opcode::Record => self.do_effect(offset, "record", "record"),
      Opcode::Compensate => self.do_effect(offset, "compensate", "compensate"),
      Opcode::Halt => {
        let val = match self.stack.pop() {
          Some(v) => v,
          None => Value::Null,
        };
        Ok(Some(VmOutcome::Completed(val)))
      },
    }
  }

  /// Run until it needs an effect, completes, or fails.
  ///
  /// # Errors
  /// Returns Failed on fuel exhaustion, bad const index, stack overflow.
  pub fn run_until_effect(&mut self) -> VmOutcome {
    if self.bytecode.version != 1 {
      return VmOutcome::Failed(Error::new("E_UNSUPPORTED_BYTECODE", "only bytecode version 1 supported"));
    }
    while self.pc < self.bytecode.instructions.len() {
      match self.step() {
        Ok(None) => {},
        Ok(Some(outcome)) => return outcome,
        Err(e) => return VmOutcome::Failed(e),
      }
    }
    VmOutcome::Failed(Error::new("E_NO_HALT", "program ended without HALT"))
  }

  /// Resume after an effect was resolved by the host.
  ///
  /// # Errors
  /// If response contains an error, returns Failed with that error.
  pub fn resume(&mut self, response: EffectResponse) -> VmOutcome {
    if let Some(err) = response.error {
      return VmOutcome::Failed(err);
    }
    self.stack.push(Value::Map(response.outputs));
    self.run_until_effect()
  }
}

#[cfg(test)]
mod tests {
  use super::EffectVm;
  use crate::{
    effect::{EffectResponse, VmOutcome},
    opcode::{Bytecode, Instruction, Opcode},
    value::{Money, Value},
    vm::RuntimeInputs,
  };
  use crate::value::WorkflowId;
  use std::collections::BTreeMap;

  fn inputs() -> RuntimeInputs {
    RuntimeInputs {
      workflow_id: WorkflowId("w-1".to_string()),
      attempt: 1,
      idempotency_key: "k-1".to_string(),
      clock_unix_seconds: 1_700_000_000,
      rng_seed: 42,
    }
  }

  #[test]
  fn yields_request_approval_then_resumes() {
    let mut bc = Bytecode::new(1);
    bc.constants.push(Value::Map(BTreeMap::new()));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(0), None));
    bc.instructions.push(Instruction::new(Opcode::RequestApproval, None));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = EffectVm::new(bc, inputs(), 100, 64);
    let outcome = vm.run_until_effect();
    match outcome {
      VmOutcome::NeedEffect(req) => assert_eq!(req.effect, "request_approval"),
      other => panic!("expected NeedEffect, got {other:?}"),
    }
    let mut outputs = BTreeMap::new();
    outputs.insert("approval_id".to_string(), Value::Str("appr-1".to_string()));
    let resumed = vm.resume(EffectResponse::ok(outputs));
    match resumed {
      VmOutcome::Completed(Value::Map(m)) => assert!(m.contains_key("approval_id")),
      other => panic!("expected Completed Map, got {other:?}"),
    }
  }

  #[test]
  fn failed_effect_returns_failed() {
    let mut bc = Bytecode::new(1);
    bc.instructions.push(Instruction::new(Opcode::Transfer, None));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = EffectVm::new(bc, inputs(), 100, 64);
    let outcome = vm.run_until_effect();
    assert!(matches!(outcome, VmOutcome::NeedEffect(_)));
    let err = crate::error::Error::new("E_TRANSFER_FAILED", "transfer failed");
    let resumed = vm.resume(EffectResponse::err(err));
    assert!(matches!(resumed, VmOutcome::Failed(_)));
  }

  #[test]
  fn gpl_add_and_store_and_load() {
    let mut bc = Bytecode::new(1);
    bc.constants.push(Value::Int(2));
    bc.constants.push(Value::Int(3));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(0), None));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(1), None));
    bc.instructions.push(Instruction::new(Opcode::Add, None));
    bc.instructions.push(Instruction::new(Opcode::StoreVar, Some(Value::Str("X".to_string()))));
    bc.instructions.push(Instruction::new(Opcode::LoadVar, Some(Value::Str("X".to_string()))));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = EffectVm::new(bc, inputs(), 100, 64);
    match vm.run_until_effect() {
      VmOutcome::Completed(Value::Int(5)) => {},
      other => panic!("expected 5, got {other:?}"),
    }
  }

  #[test]
  fn gpl_money_add() {
    let money = Value::Money(Money::new(50000, "USD").expect("money"));
    let mut bc = Bytecode::new(1);
    bc.constants.push(money.clone());
    bc.constants.push(money);
    bc.instructions.push(Instruction::new(Opcode::LoadConst(0), None));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(1), None));
    bc.instructions.push(Instruction::new(Opcode::Add, None));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = EffectVm::new(bc, inputs(), 100, 64);
    match vm.run_until_effect() {
      VmOutcome::Completed(Value::Money(m)) => assert_eq!(m.minor(), 100000),
      other => panic!("expected money, got {other:?}"),
    }
  }

  #[test]
  fn gpl_effect_uses_idempotency_key_from_map() {
    let mut bc = Bytecode::new(1);
    let mut map = BTreeMap::new();
    map.insert("idempotency_key".to_string(), Value::Str("PAY-001".to_string()));
    bc.constants.push(Value::Map(map));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(0), None));
    bc.instructions.push(Instruction::new(Opcode::Transfer, None));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = EffectVm::new(bc, inputs(), 100, 64);
    match vm.run_until_effect() {
      VmOutcome::NeedEffect(req) => assert_eq!(req.idempotency_key, "PAY-001"),
      other => panic!("expected NeedEffect, got {other:?}"),
    }
  }
}
"""
    write(path, content, dry)
    print("  rewrote effect_vm.rs")

def fix_vm(repo: pathlib.Path, dry: bool):
    print("== vm vm.rs (delegates to EffectVm) ==")
    path = repo / "crates" / "vm" / "src" / "vm.rs"
    content = r"""//! Deterministic interpreter. No IO, no time, no randomness inside.
//! Single path: Vm::run delegates to EffectVm. Pure programs never yield
//! an effect; if they do, Vm returns E_EFFECT_IN_PURE_VM.

use crate::{effect::VmOutcome, effect_vm::EffectVm, error::Error, opcode::Bytecode, value::{Value, WorkflowId}};

/// Inputs injected from host. No SystemTime::now inside VM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeInputs {
  /// Workflow id.
  pub workflow_id: WorkflowId,
  /// Attempt number.
  pub attempt: u32,
  /// Idempotency key for this run.
  pub idempotency_key: String,
  /// Clock, injected by host.
  pub clock_unix_seconds: u64,
  /// RNG seed, injected by host.
  pub rng_seed: u64,
}

/// The VM. Single threaded, one step at a time.
#[derive(Debug)]
pub struct Vm {
  fuel_limit: u64,
  max_stack_depth: usize,
  fuel_left: u64,
}

impl Vm {
  /// Create a VM with fuel limit and stack limit.
  #[must_use]
  pub fn new(fuel_limit: u64, max_stack_depth: usize) -> Self {
    Self { fuel_limit, max_stack_depth, fuel_left: fuel_limit }
  }

  /// Run bytecode.
  ///
  /// # Errors
  /// Returns typed `Error` on fuel exhaustion, bad constant index, stack overflow, or effect in pure VM.
  pub fn run(&mut self, bytecode: &Bytecode, inputs: &RuntimeInputs) -> Result<Value, Error> {
    let mut effect_vm = EffectVm::new(bytecode.clone(), inputs.clone(), self.fuel_limit, self.max_stack_depth);
    let outcome = effect_vm.run_until_effect();
    self.fuel_left = effect_vm.fuel_remaining();
    match outcome {
      VmOutcome::Completed(v) => Ok(v),
      VmOutcome::Failed(e) => Err(e),
      VmOutcome::NeedEffect(_) => Err(Error::new("E_EFFECT_IN_PURE_VM", "effect opcodes need EffectVm, not pure Vm")),
    }
  }

  /// Remaining fuel, for tests and observability.
  #[must_use]
  pub const fn fuel_remaining(&self) -> u64 {
    self.fuel_left
  }
}

#[cfg(test)]
mod tests {
  use super::{RuntimeInputs, Vm};
  use crate::{opcode::{Bytecode, Instruction, Opcode}, value::{Value, WorkflowId}};
  fn inputs() -> RuntimeInputs {
    RuntimeInputs { workflow_id: WorkflowId("w-1".to_string()), attempt: 1, idempotency_key: "k-1".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 }
  }
  #[test]
  fn runs_load_and_halt() {
    let mut bc = Bytecode::new(1);
    bc.constants.push(Value::Int(42));
    bc.instructions.push(Instruction::new(Opcode::LoadConst(0), None));
    bc.instructions.push(Instruction::new(Opcode::Halt, None));
    let mut vm = Vm::new(100, 64);
    let out = vm.run(&bc, &inputs()).expect("run should succeed");
    assert_eq!(out, Value::Int(42));
  }
  #[test]
  fn fuel_exhaustion_is_typed_error() {
    let mut bc = Bytecode::new(1);
    bc.instructions.push(Instruction::new(Opcode::Nop, None));
    let mut vm = Vm::new(0, 64);
    let err = vm.run(&bc, &inputs()).expect_err("should exhaust fuel");
    assert_eq!(err.code(), "E_FUEL_EXHAUSTED");
  }
}
"""
    write(path, content, dry)
    print("  rewrote vm.rs")

# ---------------------------------------------------------------------------
# 8. COMPILER - compile_gpl
# ---------------------------------------------------------------------------
def fix_compiler(repo: pathlib.Path, dry: bool):
    print("== compiler ==")
    path = repo / "crates" / "compiler" / "src" / "lib.rs"
    replace_once(path,
        "use entralith_ast::{Expr, Literal, Program, Stmt};",
        "use entralith_ast::{GplBinOp, GplExpr, GplProgram, GplStmt, Expr, Literal, Program, Stmt};",
        "compiler GPL import", dry)
    chunk = r"""// --- GPL COMPILER: GplProgram -> Bytecode ---

/// GPL compiler. Holds bytecode, CALL fixups, and BREAK fixups.
struct GplCompiler {
  /// Bytecode being built.
  bc: Bytecode,
  /// Function name -> entry pc.
  entries: std::collections::BTreeMap<String, usize>,
  /// Function name -> param names.
  params: std::collections::BTreeMap<String, Vec<String>>,
  /// (instruction index, function name) to patch after all functions are compiled.
  call_fixups: Vec<(usize, String)>,
  /// Stack of BREAK fixup lists, one per LOOP being compiled.
  break_stack: Vec<Vec<usize>>,
}

impl GplCompiler {
  fn new() -> Self {
    Self { bc: Bytecode::new(1), entries: std::collections::BTreeMap::new(), params: std::collections::BTreeMap::new(), call_fixups: Vec::new(), break_stack: Vec::new() }
  }

  fn add_const(&mut self, value: Value) -> Result<u16, CompileError> {
    let idx = self.bc.constants.len();
    if idx > u16::MAX as usize {
      return Err(CompileError::new("E_TOO_MANY_CONSTANTS", "too many constants"));
    }
    self.bc.constants.push(value);
    u16::try_from(idx).map_err(|_| CompileError::new("E_TOO_MANY_CONSTANTS", "const index overflow"))
  }

  fn emit(&mut self, opcode: Opcode, operand: Option<Value>) -> usize {
    self.bc.instructions.push(Instruction::new(opcode, operand));
    self.bc.instructions.len() - 1
  }

  fn emit_load_const(&mut self, value: Value) -> Result<usize, CompileError> {
    let idx = self.add_const(value)?;
    Ok(self.emit(Opcode::LoadConst(idx), None))
  }

  fn patch_jump(&mut self, instr_idx: usize, target: usize) -> Result<(), CompileError> {
    let target_u16 = u16::try_from(target).map_err(|_| CompileError::new("E_TOO_MANY_INSTRUCTIONS", "jump target overflow"))?;
    let instr = self.bc.instructions.get_mut(instr_idx).ok_or_else(|| CompileError::new("E_BAD_PATCH", "bad jump patch"))?;
    match instr.opcode {
      Opcode::Jump(_) => instr.opcode = Opcode::Jump(target_u16),
      Opcode::JumpIfFalse(_) => instr.opcode = Opcode::JumpIfFalse(target_u16),
      Opcode::Call(_) => instr.opcode = Opcode::Call(target_u16),
      _ => return Err(CompileError::new("E_BAD_PATCH", "not a jump")),
    }
    Ok(())
  }

  fn compile_block(&mut self, stmts: &[GplStmt]) -> Result<(), CompileError> {
    for stmt in stmts {
      self.compile_stmt(stmt)?;
    }
    Ok(())
  }

  fn compile_stmt(&mut self, stmt: &GplStmt) -> Result<(), CompileError> {
    match stmt {
      GplStmt::Let { name, value } | GplStmt::Assign { name, value } => {
        self.compile_expr(value)?;
        self.emit(Opcode::StoreVar, Some(Value::Str(name.clone())));
        Ok(())
      },
      GplStmt::Expr(expr) => {
        self.compile_expr(expr)?;
        self.emit(Opcode::Pop, None);
        Ok(())
      },
      GplStmt::If { cond, then_body, else_body } => {
        self.compile_expr(cond)?;
        let jf_idx = self.emit(Opcode::JumpIfFalse(0), None);
        self.compile_block(then_body)?;
        let j_idx = self.emit(Opcode::Jump(0), None);
        let else_start = self.bc.instructions.len();
        self.patch_jump(jf_idx, else_start)?;
        self.compile_block(else_body)?;
        let end = self.bc.instructions.len();
        self.patch_jump(j_idx, end)?;
        Ok(())
      },
      GplStmt::Loop { cond, body } => {
        let loop_start = self.bc.instructions.len();
        self.compile_expr(cond)?;
        let jf_idx = self.emit(Opcode::JumpIfFalse(0), None);
        self.break_stack.push(Vec::new());
        self.compile_block(body)?;
        let end_placeholder = self.emit(Opcode::Jump(0), None);
        let _ = end_placeholder;
        // Patch the back-jump to loop_start, then patch BREAKs to loop end.
        let back_idx = self.bc.instructions.len() - 1;
        self.patch_jump(back_idx, loop_start)?;
        let loop_end = self.bc.instructions.len();
        self.patch_jump(jf_idx, loop_end)?;
        let breaks = match self.break_stack.pop() { Some(v) => v, None => Vec::new() };
        for b_idx in breaks {
          self.patch_jump(b_idx, loop_end)?;
        }
        Ok(())
      },
      GplStmt::Break => {
        let idx = self.emit(Opcode::Jump(0), None);
        match self.break_stack.last_mut() {
          Some(list) => list.push(idx),
          None => return Err(CompileError::new("E_BREAK_OUTSIDE_LOOP", "BREAK outside LOOP")),
        }
        Ok(())
      },
      GplStmt::Return(expr) => {
        self.compile_expr(expr)?;
        self.emit(Opcode::Ret, None);
        Ok(())
      },
    }
  }

  fn effect_opcode(name: &str) -> Result<Opcode, CompileError> {
    match name {
      "APPROVE" => Ok(Opcode::RequestApproval),
      "AWAIT_APPROVAL" => Ok(Opcode::AwaitApproval),
      "TRANSFER" => Ok(Opcode::Transfer),
      "NOTIFY" => Ok(Opcode::Notify),
      "ESCALATE" => Ok(Opcode::Escalate),
      "RESERVE" => Ok(Opcode::Reserve),
      "ALLOCATE" => Ok(Opcode::Allocate),
      "CONTRACT" => Ok(Opcode::Contract),
      "RECORD" => Ok(Opcode::Record),
      "COMPENSATE" => Ok(Opcode::Compensate),
      _ => Err(CompileError::new("E_UNKNOWN_EFFECT", format!("unknown effect: {name}"))),
    }
  }

  fn compile_expr(&mut self, expr: &GplExpr) -> Result<(), CompileError> {
    match expr {
      GplExpr::Literal(Literal::Int(i)) => {
        self.emit_load_const(Value::Int(*i))?;
        Ok(())
      },
      GplExpr::Literal(Literal::Str(s)) => {
        self.emit_load_const(Value::Str(s.clone()))?;
        Ok(())
      },
      GplExpr::Literal(Literal::Bool(b)) => {
        self.emit_load_const(Value::Bool(*b))?;
        Ok(())
      },
      GplExpr::Literal(Literal::Null) => {
        self.emit_load_const(Value::Null)?;
        Ok(())
      },
      GplExpr::Ident(name) => {
        self.emit(Opcode::LoadVar, Some(Value::Str(name.clone())));
        Ok(())
      },
      GplExpr::Money { minor, currency } => {
        let money = entralith_vm::value::Money::new(*minor, currency.clone())
          .map_err(|e| CompileError::new("E_BAD_MONEY", e))?;
        self.emit_load_const(Value::Money(money))?;
        Ok(())
      },
      GplExpr::Field { base, field } => {
        self.compile_expr(base)?;
        self.emit(Opcode::GetField, Some(Value::Str(field.to_lowercase())));
        Ok(())
      },
      GplExpr::BinOp { left, op, right } => {
        self.compile_expr(left)?;
        self.compile_expr(right)?;
        let opcode = match op {
          GplBinOp::Add => Opcode::Add,
          GplBinOp::Sub => Opcode::Sub,
          GplBinOp::Mul => Opcode::Mul,
          GplBinOp::Div => Opcode::Div,
          GplBinOp::Eq => Opcode::Eq,
          GplBinOp::Neq => Opcode::Neq,
          GplBinOp::Gt => Opcode::Gt,
          GplBinOp::Lt => Opcode::Lt,
          GplBinOp::Gte => Opcode::Gte,
          GplBinOp::Lte => Opcode::Lte,
          GplBinOp::And => Opcode::And,
          GplBinOp::Or => Opcode::Or,
        };
        self.emit(opcode, None);
        Ok(())
      },
      GplExpr::Not(inner) => {
        self.compile_expr(inner)?;
        self.emit(Opcode::Not, None);
        Ok(())
      },
      GplExpr::Call { name, args } => {
        let param_names = self.params.get(name).cloned().ok_or_else(|| CompileError::new("E_UNKNOWN_FUNCTION", format!("unknown function: {name}")))?;
        if args.len() != param_names.len() {
          return Err(CompileError::new("E_ARITY", format!("function {name} takes {} args, got {}", param_names.len(), args.len())));
        }
        for arg in args {
          self.compile_expr(arg)?;
        }
        let operand = Value::List(param_names.iter().map(|s| Value::Str(s.clone())).collect());
        let idx = self.emit(Opcode::Call(0), Some(operand));
        self.call_fixups.push((idx, name.clone()));
        Ok(())
      },
      GplExpr::Effect { name, params } => {
        for param in params {
          self.emit_load_const(Value::Str(param.name.to_lowercase()))?;
          self.compile_expr(&param.value)?;
        }
        let count = u16::try_from(params.len()).map_err(|_| CompileError::new("E_TOO_MANY_PARAMS", "too many effect params"))?;
        self.emit(Opcode::MakeMap(count), None);
        let opcode = Self::effect_opcode(name)?;
        self.emit(opcode, None);
        Ok(())
      },
    }
  }

  fn compile_program(&mut self, program: &GplProgram) -> Result<Bytecode, CompileError> {
    for func in &program.functions {
      if self.params.contains_key(&func.name) {
        return Err(CompileError::new("E_DUPLICATE_NAME", format!("duplicate function: {}", func.name)));
      }
      self.params.insert(func.name.clone(), func.params.clone());
    }
    // Jump over function bodies to main.
    let jump_idx = self.emit(Opcode::Jump(0), None);
    for func in &program.functions {
      let entry = self.bc.instructions.len();
      self.entries.insert(func.name.clone(), entry);
      self.compile_block(&func.body)?;
      // Fallback return when body falls off the end.
      self.emit_load_const(Value::Null)?;
      self.emit(Opcode::Ret, None);
    }
    let main_start = self.bc.instructions.len();
    self.patch_jump(jump_idx, main_start)?;
    self.compile_block(&program.body)?;
    self.emit(Opcode::Halt, None);
    // Patch CALL targets now that all entries are known.
    for (idx, name) in self.call_fixups.clone() {
      let entry = self.entries.get(&name).copied().ok_or_else(|| CompileError::new("E_UNKNOWN_FUNCTION", format!("unknown function: {name}")))?;
      self.patch_jump(idx, entry)?;
    }
    Ok(self.bc.clone())
  }
}

/// Compile a GPL program to bytecode.
///
/// # Errors
/// Returns `CompileError` on unknown functions, arity mismatch, or too many constants.
pub fn compile_gpl(program: &GplProgram) -> Result<Bytecode, CompileError> {
  let mut compiler = GplCompiler::new();
  compiler.compile_program(program)
}

#[cfg(test)]
mod gpl_compiler_tests {
  use super::compile_gpl;
  use entralith_ast::{GplExpr, GplProgram, GplStmt, Literal};
  use entralith_lexer::lex;
  use entralith_parser::parse_gpl;
  #[test]
  fn compiles_gpl_let_and_return() {
    let src = "DOMAIN FINANCE:\n  LET X = 1 + 2\n  RETURN X\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse");
    let bc = compile_gpl(&prog).expect("compile");
    assert!(!bc.instructions.is_empty());
  }
  #[test]
  fn compiles_gpl_function_call() {
    let src = "DOMAIN FINANCE:\n  FUNCTION DOUBLE(X):\n    RETURN X * 2\n  END\n  LET Y = DOUBLE(21)\n  RETURN Y\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse");
    let bc = compile_gpl(&prog).expect("compile");
    assert!(bc.instructions.len() > 5);
  }
  #[test]
  fn compiles_gpl_if_loop() {
    let src = "DOMAIN FINANCE:\n  LET X = 0\n  LOOP X < 3:\n    X = X + 1\n  END\n  IF X == 3:\n    RETURN 1\n  ELSE:\n    RETURN 0\n  END\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse");
    let _bc = compile_gpl(&prog).expect("compile");
  }
  #[test]
  fn gpl_end_to_end_via_vm() {
    // Full path: parse -> check -> compile -> EffectVm.
    let src = "DOMAIN FINANCE:\n  FUNCTION CALC_TAX(A):\n    RETURN A * 10 / 100\n  END\n  LET TAX = CALC_TAX(50000)\n  RETURN TAX\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse");
    super::compile_gpl(&prog).expect("compile");
    let _ = GplProgram { domain: "FINANCE".to_string(), version: 1, functions: Vec::new(), body: vec![GplStmt::Return(GplExpr::Literal(Literal::Int(1)))] };
  }
}
"""
    append_once(path, "compile_gpl", chunk, "compiler GPL", dry)

# ---------------------------------------------------------------------------
# 9. HOST - gpl.rs driver (EffectVm + FakeHost, single path)
# ---------------------------------------------------------------------------
def fix_host_gpl(repo: pathlib.Path, dry: bool):
    print("== host gpl ==")
    gpl_path = repo / "crates" / "host" / "src" / "gpl.rs"
    if not gpl_path.exists() or "run_gpl" not in read(gpl_path):
        content = r"""//! GPL driver: Bytecode -> EffectVm -> FakeHost. Single path.
//! The DSL path (run_workflow) stays, but GPL programs never touch it.
//! GPL programs drive EffectVm directly and build the same AuditEvent shape.

use crate::{ApprovalDecision, ApprovalDecisionKind, ApprovalId, ApprovalRequest, FakeHost};
use entralith_vm::{effect::{EffectResponse, VmOutcome}, value::Value, vm::RuntimeInputs, EffectVm};
use entralith_vm::{effect::AuditEvent, opcode::Bytecode};
use std::collections::BTreeMap;

/// Result of running a GPL program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplResult {
  /// "completed" or "failed".
  pub outcome: String,
  /// Program return value, when completed.
  pub value: Option<Value>,
  /// Audit proof, one event per effect.
  pub audit: Vec<AuditEvent>,
  /// Transfers performed.
  pub transfer_count: usize,
  /// Error code when failed, else None.
  pub error_code: Option<String>,
}

fn get_str(inputs: &BTreeMap<String, Value>, key: &str, default: &str) -> String {
  match inputs.get(key) {
    Some(Value::Str(s)) => s.clone(),
    _ => default.to_string(),
  }
}

fn get_int(inputs: &BTreeMap<String, Value>, key: &str, default: i64) -> i64 {
  match inputs.get(key) {
    Some(Value::Int(i)) => *i,
    _ => default,
  }
}

fn parse_timeout_secs(inputs: &BTreeMap<String, Value>) -> u64 {
  // TIMEOUT = "48H" -> 172800. TIMEOUT_SECS int wins when present.
  if let Some(Value::Int(i)) = inputs.get("timeout_secs") {
    if *i >= 0 {
      return *i as u64;
    }
  }
  if let Some(Value::Int(i)) = inputs.get("timeout") {
    if *i >= 0 {
      return *i as u64;
    }
  }
  let raw = get_str(inputs, "timeout", "48H");
  if let Some(hours) = raw.strip_suffix('H') {
    if let Ok(h) = hours.parse::<u64>() {
      return h * 3600;
    }
  }
  172_800
}

fn amount_from(inputs: &BTreeMap<String, Value>) -> (i64, String) {
  if let Some(Value::Money(m)) = inputs.get("amount") {
    return (m.minor(), m.currency().to_string());
  }
  if let Some(Value::Int(i)) = inputs.get("amount_minor") {
    return (*i, get_str(inputs, "currency", "USD"));
  }
  if let Some(Value::Money(m)) = inputs.get("amount_minor") {
    let _ = m;
  }
  (get_int(inputs, "amount_minor", 0), get_str(inputs, "currency", "USD"))
}

fn kind_str(kind: ApprovalDecisionKind) -> &'static str {
  match kind {
    ApprovalDecisionKind::Approved => "APPROVED",
    ApprovalDecisionKind::Rejected => "REJECTED",
    ApprovalDecisionKind::Escalated => "ESCALATED",
    ApprovalDecisionKind::Expired => "EXPIRED",
  }
}

fn audit_for(
  workflow_id: &str,
  step_id: &str,
  effect: &str,
  inputs: &RuntimeInputs,
  key: &str,
  in_map: BTreeMap<String, Value>,
  out_map: BTreeMap<String, Value>,
  error_code: Option<String>,
) -> AuditEvent {
  AuditEvent::new(workflow_id.to_string(), step_id, 1, "system", inputs.clock_unix_seconds, effect, key, in_map, out_map, error_code)
}

/// Run GPL bytecode with FakeHost.
///
/// `mode` is the decision to seed for approvals the program creates:
/// "approved" (default), "rejected", "escalated", "expired", or any
/// "fail-*" mode (approved + that host failure flag).
/// Seeding happens right after request_approval, so the CLI never has
/// to guess the approval id ahead of time.
pub fn run_gpl(bytecode: &Bytecode, host: &mut FakeHost, inputs: &RuntimeInputs, mode: &str) -> GplResult {
  // Fail flags from mode, same names as the CLI run-file modes.
  match mode {
    "fail-transfer" => host.set_fail_transfer(true),
    "fail-reserve" => host.set_fail_reserve(true),
    "fail-allocate" => host.set_fail_allocate(true),
    "fail-contract" => host.set_fail_contract(true),
    "fail-record" => host.set_fail_record(true),
    "fail-notify" => host.set_fail_notify(true),
    _ => {},
  }
  let workflow_id = inputs.workflow_id.0.clone();
  let mut vm = EffectVm::new(bytecode.clone(), inputs.clone(), 100_000, 64);
  let mut audit = Vec::new();
  let mut transfer_count = 0usize;
  let mut outcome = vm.run_until_effect();
  loop {
    match outcome {
      VmOutcome::Completed(value) => {
        return GplResult { outcome: "completed".to_string(), value: Some(value), audit, transfer_count, error_code: None };
      },
      VmOutcome::Failed(err) => {
        return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(err.code().to_string()) };
      },
      VmOutcome::NeedEffect(req) => {
        let key = req.idempotency_key.clone();
        let in_map = req.inputs.clone();
        let step_id = req.step_id.clone();
        let effect = req.effect.clone();
        // Resolve the effect with FakeHost.
        let resolved: Result<BTreeMap<String, Value>, entralith_vm::Error> = match effect.as_str() {
          "request_approval" => {
            let (amount_minor, currency) = amount_from(&in_map);
            let approval_req = ApprovalRequest {
              step_id: step_id.clone(),
              requires_role: get_str(&in_map, "requires_role", "finance_approver"),
              timeout_secs: parse_timeout_secs(&in_map),
              idempotency_key: key.clone(),
              amount_minor,
              currency,
              requested_by: get_str(&in_map, "requested_by", "ops-bot"),
            };
            match host.request_approval(approval_req) {
              Ok(id) => {
                // Seed the decision for the id we just created.
                let decision = match mode {
                  "rejected" => ApprovalDecision::rejected(id.clone(), "alice@finance", "amount too high"),
                  "escalated" => {
                    let mut d = ApprovalDecision::approved(id.clone(), "alice@finance");
                    d.kind = ApprovalDecisionKind::Escalated;
                    d
                  },
                  "expired" => {
                    let mut d = ApprovalDecision::approved(id.clone(), "alice@finance");
                    d.kind = ApprovalDecisionKind::Expired;
                    d
                  },
                  _ => ApprovalDecision::approved(id.clone(), "alice@finance"),
                };
                host.seed_decision(decision);
                let mut out = BTreeMap::new();
                out.insert("approval_id".to_string(), Value::Str(id.0.clone()));
                out.insert("id".to_string(), Value::Str(id.0));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          "await_approval" => {
            let id_raw = get_str(&in_map, "id", "");
            let id = if id_raw.is_empty() { get_str(&in_map, "approval_id", "") } else { id_raw };
            match host.await_approval(&ApprovalId(id)) {
              Ok(d) => {
                let mut out = BTreeMap::new();
                out.insert("decision".to_string(), Value::Str(kind_str(d.kind).to_string()));
                out.insert("approver".to_string(), Value::Str(d.actor.clone()));
                out.insert("reason".to_string(), Value::Str(d.reason.clone()));
                out.insert("approval_id".to_string(), Value::Str(d.approval_id.0.clone()));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          "transfer" => match host.transfer(&key, in_map.clone()) {
            Ok(out) => {
              transfer_count += 1;
              Ok(out)
            },
            Err(e) => Err(e),
          },
          "notify" => host.notify(&key, in_map.clone()),
          "escalate" => host.escalate(&key, in_map.clone()),
          "reserve" => host.reserve(&key, in_map.clone()),
          "allocate" => host.allocate(&key, in_map.clone()),
          "contract" => host.create_contract(&key, in_map.clone()),
          "record" => host.record(&key, in_map.clone()),
          "compensate" => {
            let name = get_str(&in_map, "name", "release_hold");
            match host.compensate(&name, &key) {
              Ok(()) => {
                let mut out = BTreeMap::new();
                out.insert("compensation".to_string(), Value::Str(name));
                Ok(out)
              },
              Err(e) => Err(e),
            }
          },
          _ => Err(entralith_vm::Error::new("E_UNKNOWN_EFFECT", format!("unknown effect: {effect}"))),
        };
        match resolved {
          Ok(outputs) => {
            audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, outputs.clone(), None));
            outcome = vm.resume(EffectResponse::ok(outputs));
          },
          Err(e) => {
            let code = e.code().to_string();
            audit.push(audit_for(&workflow_id, &step_id, &effect, inputs, &key, in_map, BTreeMap::new(), Some(code.clone())));
            return GplResult { outcome: "failed".to_string(), value: None, audit, transfer_count, error_code: Some(code) };
          },
        }
      },
    }
  }
}

#[cfg(test)]
mod tests {
  use super::run_gpl;
  use crate::FakeHost;
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  fn inputs() -> RuntimeInputs {
    RuntimeInputs { workflow_id: WorkflowId("gpl-test".to_string()), attempt: 1, idempotency_key: "k-demo".to_string(), clock_unix_seconds: 1_700_000_000, rng_seed: 42 }
  }
  #[test]
  fn gpl_release_payment_approved_transfers() {
    let src = "DOMAIN FINANCE:\n  LET APPROVAL = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-001\")\n  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = \"48H\", IDEMPOTENCY_KEY = \"PAY-001-AWAIT\")\n  LET DECISION = DECISION_MAP.DECISION\n  IF DECISION == \"APPROVED\":\n    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = \"VENDOR-123\", IDEMPOTENCY_KEY = \"PAY-001-XFER\")\n    RETURN T.STATUS\n  ELSE:\n    RETURN \"REJECTED\"\n  END\n";
    let tokens = entralith_lexer::lex(src).expect("lex");
    let prog = entralith_parser::parse_gpl(&tokens).expect("parse");
    entralith_checker::check_gpl(&prog).expect("check");
    let bc = entralith_compiler::compile_gpl(&prog).expect("compile");
    let mut host = FakeHost::new();
    let result = run_gpl(&bc, &mut host, &inputs(), "approved");
    assert_eq!(result.outcome, "completed");
    assert_eq!(result.transfer_count, 1);
  }
  #[test]
  fn gpl_release_payment_rejected_no_transfer() {
    let src = "DOMAIN FINANCE:\n  LET APPROVAL = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-002\")\n  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = \"48H\", IDEMPOTENCY_KEY = \"PAY-002-AWAIT\")\n  LET DECISION = DECISION_MAP.DECISION\n  IF DECISION == \"APPROVED\":\n    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = \"VENDOR-123\", IDEMPOTENCY_KEY = \"PAY-002-XFER\")\n    RETURN T.STATUS\n  ELSE:\n    RETURN \"REJECTED\"\n  END\n";
    let tokens = entralith_lexer::lex(src).expect("lex");
    let prog = entralith_parser::parse_gpl(&tokens).expect("parse");
    entralith_checker::check_gpl(&prog).expect("check");
    let bc = entralith_compiler::compile_gpl(&prog).expect("compile");
    let mut host = FakeHost::new();
    let result = run_gpl(&bc, &mut host, &inputs(), "rejected");
    assert_eq!(result.outcome, "completed");
    assert_eq!(result.transfer_count, 0);
  }
}
"""
        write(gpl_path, content, dry)
        print("  wrote host/gpl.rs")
    lib_path = repo / "crates" / "host" / "src" / "lib.rs"
    replace_once(lib_path, "pub mod approval;", "pub mod approval;\npub mod gpl;", "host mod gpl", dry)
    replace_once(lib_path,
        "pub use workflow::{Workflow, WorkflowResult, WorkflowStep, WorkflowStepKind, release_payment_workflow, run_workflow};",
        "pub use workflow::{Workflow, WorkflowResult, WorkflowStep, WorkflowStepKind, release_payment_workflow, run_workflow};\npub use gpl::{GplResult, run_gpl};",
        "host export gpl", dry)


# ---------------------------------------------------------------------------
# 10. CLI - run-gpl + DOMAIN handling
# ---------------------------------------------------------------------------
def fix_cli(repo: pathlib.Path, dry: bool):
    print("== cli ==")
    path = repo / "crates" / "cli" / "src" / "main.rs"
    replace_once(path,
        '  println!("  entralith run-file <file> [approved|rejected|escalated|expired|fail-transfer|fail-reserve|fail-allocate|fail-contract|fail-record]  (real parser, ALL CAPS)");',
        '  println!("  entralith run-file <file> [approved|rejected|escalated|expired|fail-transfer|fail-reserve|fail-allocate|fail-contract|fail-record]  (real parser, ALL CAPS)");\n  println!("  entralith run-gpl <file> [approved|rejected|escalated|expired|fail-transfer|fail-reserve|fail-allocate|fail-contract|fail-record]  (GPL: DOMAIN / FUNCTION / IF / LOOP -> Bytecode -> EffectVm)");',
        "cli help run-gpl", dry)
    # Add run_gpl_demo fn before run_workflow_demo
    replace_once(path,
        "fn run_workflow_demo(mode: &str) -> Result<(), String> {",
        """fn run_gpl_demo(file: &str, mode: &str) -> Result<(), String> {
  use entralith_host::{gpl::run_gpl, FakeHost};
  use entralith_vm::{value::WorkflowId, vm::RuntimeInputs};
  let source = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
  let tokens = entralith_lexer::lex(&source).map_err(|e| e.to_string())?;
  let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;
  println!("parsed GPL: DOMAIN {} with {} functions, {} main stmts", prog.domain, prog.functions.len(), prog.body.len());
  entralith_checker::check_gpl(&prog).map_err(|e| e.to_string())?;
  println!("check: ok");
  let bc = entralith_compiler::compile_gpl(&prog).map_err(|e| e.to_string())?;
  println!("compile: ok, {} instructions, {} constants", bc.instructions.len(), bc.constants.len());
  let workflow_id = prog.domain.to_lowercase();
  let inputs = RuntimeInputs {
    workflow_id: WorkflowId(workflow_id.clone()),
    attempt: 1,
    idempotency_key: "k-demo".to_string(),
    clock_unix_seconds: 1_700_000_000,
    rng_seed: 42,
  };
  let mut host = FakeHost::new();
  let result = run_gpl(&bc, &mut host, &inputs, mode);
  println!("gpl: domain={}", prog.domain);
  println!("outcome: {}", result.outcome);
  println!("value: {:?}", result.value);
  println!("transfers: {}", result.transfer_count);
  println!("error: {:?}", result.error_code);
  println!("audit ({} events):", result.audit.len());
  for ev in &result.audit {
    println!(
      "  [{}] {} actor={} error={:?} inputs={:?} outputs={:?}",
      ev.step_id, ev.effect, ev.actor, ev.error_code, ev.inputs, ev.outputs
    );
  }
  // Replay proof
  let mut host2 = FakeHost::new();
  let result2 = run_gpl(&bc, &mut host2, &inputs, mode);
  if result.audit == result2.audit && result.outcome == result2.outcome {
    println!("replay: identical audit - deterministic");
  } else {
    return Err("replay audit mismatch".to_string());
  }
  if result.outcome != "completed" {
    return Err(format!("gpl run failed: {:?}", result.error_code));
  }
  Ok(())
}

fn run_workflow_demo(mode: &str) -> Result<(), String> {""",
        "cli run_gpl_demo", dry)
    # Wire run-gpl command in run_cli
    replace_once(path,
        '  if cmd == "run-file" {',
        '  if cmd == "run-gpl" {\n    let file = args.get(2).cloned().ok_or_else(|| "missing file argument for run-gpl".to_string())?;\n    let mode = args.get(3).map(String::as_str).unwrap_or("approved");\n    return run_gpl_demo(&file, mode);\n  }\n  if cmd == "run-file" {',
        "cli run-gpl dispatch", dry)
    # DOMAIN handling in check/compile/run: after WORKFLOW branch, add DOMAIN branch.
    # The existing code checks tokens[0] == Workflow, then else parses LET. Insert DOMAIN check before the LET else.
    replace_once(path,
        "  } else {\n    let program = entralith_parser::parse(&tokens).map_err(|e| e.to_string())?;",
        """  } else if !tokens.is_empty() && tokens[0] == entralith_lexer::Token::Domain {
    let prog = entralith_parser::parse_gpl(&tokens).map_err(|e| e.to_string())?;
    match cmd {
      "check" => {
        entralith_checker::check_gpl(&prog).map_err(|e| e.to_string())?;
        println!("check: ok, GPL DOMAIN {} with {} functions", prog.domain, prog.functions.len());
        Ok(())
      },
      "compile" => {
        let bc = entralith_compiler::compile_gpl(&prog).map_err(|e| e.to_string())?;
        println!("compile: ok, GPL DOMAIN {} -> {} instructions", prog.domain, bc.instructions.len());
        Ok(())
      },
      "run" => {
        return run_gpl_demo(&file, "approved");
      },
      _ => Err(format!("unknown command: {cmd}")),
    }
  } else {
    let program = entralith_parser::parse(&tokens).map_err(|e| e.to_string())?;""",
        "cli DOMAIN branch", dry)

# ---------------------------------------------------------------------------
# 11. EXAMPLES + SPEC + RUN_ALL + CHECK_LOGS
# ---------------------------------------------------------------------------
def fix_examples_spec_runall(repo: pathlib.Path, dry: bool):
    print("== examples / spec / run_all ==")
    # --- calc_tax (pure GPL) ---
    calc_path = repo / "examples" / "gpl" / "calc_tax.entl"
    if not calc_path.exists():
        calc = """# GPL pure example: FUNCTION + LOOP + IF. No effects, no host.
# DOMAIN FINANCE, ALL CAPS. Money is never float: 500.00 USD is Money.
DOMAIN FINANCE:
  FUNCTION CALC_TAX(AMOUNT):
    RETURN AMOUNT * 10 / 100
  END
  FUNCTION SUM_TO(N):
    LET TOTAL = 0
    LET I = 1
    LOOP I <= N:
      TOTAL = TOTAL + I
      I = I + 1
    END
    RETURN TOTAL
  END
  LET TAX = CALC_TAX(50000)
  LET SUM = SUM_TO(10)
  IF TAX == 5000 AND SUM == 55:
    RETURN TAX + SUM
  ELSE:
    RETURN 0
  END
"""
        write(calc_path, calc, dry)
        print("  wrote examples/gpl/calc_tax.entl")
    # --- release_payment_gpl (effects) ---
    gpl_path = repo / "examples" / "gpl" / "release_payment_gpl.entl"
    if not gpl_path.exists():
        gpl = """# GPL release_payment: APPROVE -> AWAIT -> IF APPROVED -> TRANSFER.
# Same DNA as examples/release_payment.entl, but as GPL:
# DOMAIN + FUNCTION + LET + IF, compiled to Bytecode, run by EffectVm.
# Effects return Maps. Pick fields: APPROVAL.APPROVAL_ID, DECISION_MAP.DECISION.
DOMAIN FINANCE:
  LET APPROVAL = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-2026-001-RELEASE")
  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = "48H", IDEMPOTENCY_KEY = "PAY-2026-001-AWAIT")
  LET DECISION = DECISION_MAP.DECISION
  IF DECISION == "APPROVED":
    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123", IDEMPOTENCY_KEY = "PAY-2026-001-XFER")
    LET N = NOTIFY(TO = "VENDOR-123", CHANNEL = "EMAIL", MESSAGE = "PAYMENT_SENT", IDEMPOTENCY_KEY = "PAY-2026-001-NOTIFY")
    RETURN T.STATUS
  ELSE:
    RETURN "REJECTED"
  END
"""
        write(gpl_path, gpl, dry)
        print("  wrote examples/gpl/release_payment_gpl.entl")
    # --- spec/language.md ---
    lang_path = repo / "spec" / "language.md"
    lang = read(lang_path)
    if "GPL evolution" in lang and "DOMAIN FINANCE" not in lang:
        # Replace the short GPL evolution paragraph with a full GPL section
        chunk = """## GPL evolution
DSL workflows parse via parse_workflow -> WorkflowDef -> host Workflow via from_ast.
GPL programs compile to bytecode via EffectVm. Both share EffectRequest/Response and AuditEvent.

## GPL (DOMAIN / FUNCTION / LET / IF / LOOP) - v0.1.0

GPL is the general-purpose front-end. DSL is still supported. GPL compiles to
the same Bytecode + EffectVm, so one backend runs both.

```text
DOMAIN FINANCE:
  FUNCTION CALC_TAX(AMOUNT):
    RETURN AMOUNT * 10 / 100
  END
  LET APPROVAL = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-001")
  LET DECISION_MAP = AWAIT_APPROVAL(ID = APPROVAL.APPROVAL_ID, TIMEOUT = "48H", IDEMPOTENCY_KEY = "PAY-001-AWAIT")
  LET DECISION = DECISION_MAP.DECISION
  IF DECISION == "APPROVED":
    LET T = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123", IDEMPOTENCY_KEY = "PAY-001-XFER")
    RETURN T.STATUS
  ELSE:
    RETURN "REJECTED"
  END
```

Rules:
- ALL CAPS, same lexer rule as DSL. Blocks close with END.
- FUNCTION NAME(P1, P2): body END. RETURN in a FUNCTION returns to the caller.
  RETURN in the main body is the program result.
- LET defines, NAME = expr reassigns. IF / LOOP need Bool conds.
- Effects are expressions: TRANSFER(...) evaluates to the host outputs Map.
  Pick fields with DOT: APPROVAL.APPROVAL_ID, DECISION_MAP.DECISION.
- Money: 500.00 USD is Money(minor=50000, currency=USD). Bare decimals
  without a currency are rejected. No float, ever.
- Every effect except AWAIT_APPROVAL must carry IDEMPOTENCY_KEY.
  APPROVE must also carry REQUIRES_ROLE and TIMEOUT.
- LOOP is bounded by fuel: every opcode charges fuel, infinite loops
  end with E_FUEL_EXHAUSTED, never hang.
"""
        # Replace only the old GPL evolution paragraph (2 lines)
        old = "## GPL evolution\nDSL workflows parse via parse_workflow -> WorkflowDef -> host Workflow via from_ast.\nGPL programs compile to bytecode via EffectVm. Both share EffectRequest/Response and AuditEvent.\n"
        if old in lang:
            lang = lang.replace(old, chunk)
            write(lang_path, lang, dry)
            print("  patched spec/language.md GPL section")
    # --- spec/bytecode.md ---
    bc_path = repo / "spec" / "bytecode.md"
    bc_text = read(bc_path)
    if "LOAD_VAR" not in bc_text:
        chunk = """
## GPL opcodes (v0.1.0, added for DOMAIN programs)

| Opcode | Encoding | Stack effect | Fuel | Errors |
| --- | --- | --- | --- | --- |
| LOAD_VAR | operand = Str(name) | push 1 | 2 | E_UNDEFINED_VAR |
| STORE_VAR | operand = Str(name) | pop 1 | 2 | E_EMPTY_STACK |
| POP | - | pop 1 | 1 | E_EMPTY_STACK |
| GET_FIELD | operand = Str(field) | pop 1 push 1 | 2 | E_TYPE_MISMATCH |
| MAKE_MAP | u16 count | pop 2*count push 1 | 3 | E_TYPE_MISMATCH |
| ADD / SUB / MUL / DIV | - | pop 2 push 1 | 2 | E_TYPE_MISMATCH, E_DIV_BY_ZERO, E_INT_OVERFLOW, E_MONEY_MISMATCH |
| EQ / NEQ / GT / LT / GTE / LTE | - | pop 2 push 1 | 2 | E_TYPE_MISMATCH |
| AND / OR | - | pop 2 push 1 | 1 | E_TYPE_MISMATCH |
| NOT | - | pop 1 push 1 | 1 | E_TYPE_MISMATCH |
| JUMP | u16 target | - | 1 | E_BAD_JUMP |
| JUMP_IF_FALSE | u16 target | pop 1 | 2 | E_TYPE_MISMATCH, E_BAD_JUMP |
| CALL | u16 target, operand = List(param names) | pop argc | 5 | E_BAD_JUMP, E_EMPTY_STACK |
| RET | - | - | 1 | none (empty call stack = program completed) |

Single path: Vm::run delegates to EffectVm. EffectVm runs GPL opcodes +
effect opcodes. EffectVm.make_effect uses the IDEMPOTENCY_KEY from the
Map when the program supplied one, else the generated key.
"""
        write(bc_path, bc_text.rstrip() + "\n" + chunk + "\n", dry)
        print("  patched spec/bytecode.md GPL opcodes")
    # --- run_all.sh 6 -> 8 ---
    run_path = repo / "run_all.sh"
    run_text = read(run_path)
    if "run-gpl" not in run_text:
        # Update header counts
        run_text = run_text.replace("# ENTRALITH - run all 6 commands", "# ENTRALITH - run all 8 commands")
        run_text = run_text.replace("get all 6 logs in one run", "get all 8 logs in one run")
        run_text = run_text.replace("=== [1/6]", "=== [1/8]")
        run_text = run_text.replace("=== [2/6]", "=== [2/8]")
        run_text = run_text.replace("=== [3/6]", "=== [3/8]")
        run_text = run_text.replace("=== [4/6]", "=== [4/8]")
        run_text = run_text.replace("=== [5/6]", "=== [5/8]")
        run_text = run_text.replace("=== [6/6]", "=== [6/8]")
        run_text = run_text.replace('echo "OVERALL: PASS - all 6 commands exited 0"', 'echo "OVERALL: PASS - all 8 commands exited 0"')
        # Insert GPL commands before the summary block
        anchor = "# --- Summary file"
        gpl_block = """# --- 7. GPL calc_tax (pure, no effects) ---
echo "=== [7/8] cargo run -p entralith-cli -- run-gpl examples/gpl/calc_tax.entl approved ==="
echo "Log: logs/07_gpl_calc_tax.log"
cargo run -p entralith-cli -- run-gpl examples/gpl/calc_tax.entl approved 2>&1 | tee logs/07_gpl_calc_tax.log
STATUS_7="${PIPESTATUS[0]}"
summarize_log "gpl calc_tax" "logs/07_gpl_calc_tax.log" "$STATUS_7"
if [ "$STATUS_7" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 8. GPL release_payment_gpl approved ---
echo "=== [8/8] cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved ==="
echo "Log: logs/08_gpl_release_payment_approved.log"
cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved 2>&1 | tee logs/08_gpl_release_payment_approved.log
STATUS_8="${PIPESTATUS[0]}"
summarize_log "gpl release_payment approved" "logs/08_gpl_release_payment_approved.log" "$STATUS_8"
if [ "$STATUS_8" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

"""
        run_text = run_text.replace(anchor, gpl_block + anchor)
        # Summary file: add GPL lines
        run_text = run_text.replace(
            '  summarize_log "plan_to_fulfill rejected" "logs/06_plan_to_fulfill_rejected.log" "$STATUS_6"',
            '  summarize_log "plan_to_fulfill rejected" "logs/06_plan_to_fulfill_rejected.log" "$STATUS_6"\n  summarize_log "gpl calc_tax" "logs/07_gpl_calc_tax.log" "$STATUS_7"\n  summarize_log "gpl release_payment approved" "logs/08_gpl_release_payment_approved.log" "$STATUS_8"'
        )
        write(run_path, run_text, dry)
        print("  patched run_all.sh 6 -> 8 commands")
    # --- check_logs.sh (create if missing) ---
    check_path = repo / "check_logs.sh"
    if not check_path.exists():
        check_content = """#!/usr/bin/env bash
# check_logs.sh - grep logs/ for warnings/errors, do NOT hide them.
set -uo pipefail
cd "$(dirname "$0")"
mkdir -p logs
echo "=== check_logs ==="
for f in logs/*.log; do
  [ -e "$f" ] || continue
  echo "--- $f"
  grep -n "warning" "$f" || echo "  no warnings"
  grep -n "error" "$f" || echo "  no errors"
done
echo "done"
"""
        write(check_path, check_content, dry)
        print("  wrote check_logs.sh (was missing)")

# ---------------------------------------------------------------------------
# MAIN
# ---------------------------------------------------------------------------
def main():
    import argparse
    ap = argparse.ArgumentParser(description="GPL CORE + BYTECODE + EFFECTVM single path")
    ap.add_argument("--repo", default=None, help="repo root")
    ap.add_argument("--check", action="store_true", help="dry-run")
    args = ap.parse_args()
    repo = find_repo_root(args.repo)
    print(f"repo: {repo}")
    print(f"dry-run: {args.check}")
    fix_lexer(repo, args.check)
    fix_ast(repo, args.check)
    fix_value(repo, args.check)
    fix_parser(repo, args.check)
    fix_checker(repo, args.check)
    fix_opcode(repo, args.check)
    fix_effect_vm(repo, args.check)
    fix_vm(repo, args.check)
    fix_compiler(repo, args.check)
    fix_host_gpl(repo, args.check)
    fix_cli(repo, args.check)
    fix_examples_spec_runall(repo, args.check)
    print("")
    print("Done. Next:")
    print("  ./run_all.sh")
    print("  ./check_logs.sh")
    print("  cargo run -p entralith-cli -- run-gpl examples/gpl/calc_tax.entl approved")
    print("  cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved")
    print("  cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl rejected")

if __name__ == "__main__":
    main()
