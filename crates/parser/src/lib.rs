#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Tokens -> AST. No type checking, no execution.
//! Parses BOTH:
//! - LET programs (GPL subset, ALL CAPS)
//! - WORKFLOW programs (DSL, ALL CAPS) via parse_workflow

use entralith_ast::{ArgValue, Condition, Expr, GplBinOp, GplExpr, GplFunc, GplParam, GplProgram, GplStmt, Literal, Param, Program, Stmt, WorkflowDef, WorkflowStepDef};
use entralith_lexer::Token;
use std::fmt;

/// Parser error with stable code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
  code: String,
  message: String,
}

impl ParseError {
  #[must_use]
  /// Create a new parse error.
  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
    Self { code: code.into(), message: message.into() }
  }
  /// Error code.
  #[must_use]
  pub fn code(&self) -> &str { &self.code }
}

impl fmt::Display for ParseError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}: {}", self.code, self.message)
  }
}

impl std::error::Error for ParseError {}

struct Parser<'a> {
  tokens: &'a [Token],
  pos: usize,
}

impl<'a> Parser<'a> {
  fn new(tokens: &'a [Token]) -> Self { Self { tokens, pos: 0 } }
  fn peek(&self) -> &Token { self.tokens.get(self.pos).unwrap_or(&Token::Eof) }
  fn next(&mut self) -> Token {
    let t = self.peek().clone();
    if self.pos < self.tokens.len() { self.pos += 1; }
    t
  }
  fn expect(&mut self, expected: &Token) -> Result<(), ParseError> {
    if self.peek() == expected { self.next(); Ok(()) } else {
      Err(ParseError::new("E_PARSE", format!("expected {expected:?}, found {:?}", self.peek())))
    }
  }
  fn expect_ident(&mut self) -> Result<String, ParseError> {
    // IDENT position can also be a keyword when author uses an effect
    // name as a step id: STEP TRANSFER = TRANSFER(...) or ON TRANSFER FAILED:
    // Lexer turns TRANSFER into Token::Transfer, not Token::Ident,
    // so accept keywords here and return their ALL CAPS text.
    match self.next() {
      Token::Ident(s) => Ok(s),
      Token::Workflow => Ok("WORKFLOW".to_string()),
      Token::Step => Ok("STEP".to_string()),
      Token::Approve => Ok("APPROVE".to_string()),
      Token::AwaitApproval => Ok("AWAIT_APPROVAL".to_string()),
      Token::Transfer => Ok("TRANSFER".to_string()),
      Token::Notify => Ok("NOTIFY".to_string()),
      Token::Escalate => Ok("ESCALATE".to_string()),
      Token::Reserve => Ok("RESERVE".to_string()),
      Token::Allocate => Ok("ALLOCATE".to_string()),
      Token::Contract => Ok("CONTRACT".to_string()),
      Token::Record => Ok("RECORD".to_string()),
      Token::Compensate => Ok("COMPENSATE".to_string()),
      Token::If => Ok("IF".to_string()),
      Token::Else => Ok("ELSE".to_string()),
      Token::On => Ok("ON".to_string()),
      Token::Failed => Ok("FAILED".to_string()),
      Token::Stop => Ok("STOP".to_string()),
      Token::Let => Ok("LET".to_string()),
      other => Err(ParseError::new("E_PARSE", format!("expected IDENT, found {other:?}"))),
    }
  }
  fn expect_str(&mut self) -> Result<String, ParseError> {
    match self.next() {
      Token::Str(s) => Ok(s),
      other => Err(ParseError::new("E_PARSE", format!("expected STRING, found {other:?}"))),
    }
  }

  // Parse params: ( NAME = VALUE, NAME = VALUE )
  fn parse_params(&mut self) -> Result<Vec<Param>, ParseError> {
    self.expect(&Token::LParen)?;
    let mut params = Vec::new();
    // Allow empty ()
    if self.peek() == &Token::RParen { self.next(); return Ok(params); }
    loop {
      let name = self.expect_ident()?;
      self.expect(&Token::Equals)?;
      let value = self.parse_arg_value()?;
      params.push(Param { name, value });
      match self.peek() {
        Token::Comma => { self.next(); continue; },
        Token::RParen => { self.next(); break; },
        other => return Err(ParseError::new("E_PARSE", format!("expected , or ), found {other:?}"))),
      }
    }
    Ok(params)
  }

  fn parse_arg_value(&mut self) -> Result<ArgValue, ParseError> {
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
    match self.next() {
      Token::Str(s) => Ok(ArgValue::Str(s)),
      Token::Int(i) => Ok(ArgValue::Int(i)),
      Token::Decimal(d) => {
        // AMOUNT = 500.00 USD  -> Amount
        if let Token::Ident(cur) = self.peek().clone() {
          self.next();
          let minor = decimal_to_minor(&d).ok_or_else(|| ParseError::new("E_PARSE", format!("bad decimal amount: {d}")))?;
          Ok(ArgValue::Amount { minor, currency: cur })
        } else {
          Ok(ArgValue::Decimal(d))
        }
      },
      Token::Ident(name) => {
        // REF: REQUEST.ID
        if self.peek() == &Token::Dot {
          self.next(); // dot
          let field = self.expect_ident()?;
          Ok(ArgValue::Ref { step: name, field })
        } else {
          Ok(ArgValue::Ident(name))
        }
      },
      other => Err(ParseError::new("E_PARSE", format!("expected param value, found {other:?}"))),
    }
  }

  fn parse_step_assign(&mut self) -> Result<WorkflowStepDef, ParseError> {
    // STEP <ID> = <KIND>(...)
    self.expect(&Token::Step)?;
    let id = self.expect_ident()?;
    self.expect(&Token::Equals)?;
    match self.next() {
      Token::Approve => { let params = self.parse_params()?; Ok(WorkflowStepDef::Approve { id, params }) },
      Token::AwaitApproval => { let params = self.parse_params()?; Ok(WorkflowStepDef::AwaitApproval { id, params }) },
      Token::Transfer => { let params = self.parse_params()?; Ok(WorkflowStepDef::Transfer { id, params }) },
      Token::Notify => { let params = self.parse_params()?; Ok(WorkflowStepDef::Notify { id, params }) },
      Token::Escalate => { let params = self.parse_params()?; Ok(WorkflowStepDef::Escalate { id, params }) },
      Token::Reserve => { let params = self.parse_params()?; Ok(WorkflowStepDef::Reserve { id, params }) },
      Token::Allocate => { let params = self.parse_params()?; Ok(WorkflowStepDef::Allocate { id, params }) },
      Token::Contract => { let params = self.parse_params()?; Ok(WorkflowStepDef::Contract { id, params }) },
      Token::Record => { let params = self.parse_params()?; Ok(WorkflowStepDef::Record { id, params }) },
      other => Err(ParseError::new("E_PARSE", format!("expected APPROVE / AWAIT_APPROVAL / TRANSFER / NOTIFY / ESCALATE / RESERVE / ALLOCATE / CONTRACT / RECORD, found {other:?}"))),
    }
  }

  // Parse a bare effect without STEP = : NOTIFY(...) , ESCALATE(...) , etc.
  // Used in ON FAILED and in IF branches where author omits STEP =.
  // Id is generated as EFFECT_<pos> so it stays deterministic and unique.
  fn parse_bare_effect(&mut self) -> Result<WorkflowStepDef, ParseError> {
    let tok = self.next();
    let pos = self.pos;
    let id = format!("BARE_{pos}");
    match tok {
      Token::Notify => { let params = self.parse_params()?; Ok(WorkflowStepDef::Notify { id, params }) },
      Token::Escalate => { let params = self.parse_params()?; Ok(WorkflowStepDef::Escalate { id, params }) },
      Token::Reserve => { let params = self.parse_params()?; Ok(WorkflowStepDef::Reserve { id, params }) },
      Token::Allocate => { let params = self.parse_params()?; Ok(WorkflowStepDef::Allocate { id, params }) },
      Token::Contract => { let params = self.parse_params()?; Ok(WorkflowStepDef::Contract { id, params }) },
      Token::Record => { let params = self.parse_params()?; Ok(WorkflowStepDef::Record { id, params }) },
      Token::Transfer => { let params = self.parse_params()?; Ok(WorkflowStepDef::Transfer { id, params }) },
      other => Err(ParseError::new("E_PARSE", format!("expected bare effect NOTIFY / ESCALATE / RESERVE / ALLOCATE / CONTRACT / RECORD / TRANSFER, found {other:?}"))),
    }
  }

  fn parse_workflow_inner(&mut self) -> Result<WorkflowDef, ParseError> {
    self.expect(&Token::Workflow)?;
    let name = self.expect_ident()?;
    // V1 -> Ident("V1")
    let version_tok = self.next();
    let version = match version_tok {
      Token::Ident(s) if s.starts_with('V') => {
        s[1..].parse::<u32>().map_err(|_| ParseError::new("E_PARSE", format!("bad version: {s}")))?
      },
      Token::Int(i) => u32::try_from(i).map_err(|_| ParseError::new("E_PARSE", "bad version"))?,
      other => return Err(ParseError::new("E_PARSE", format!("expected V1, found {other:?}"))),
    };
    self.expect(&Token::Colon)?;
    let mut steps = Vec::new();
    while self.peek() != &Token::Eof {
      match self.peek() {
        Token::Step => {
          let step = self.parse_step_assign()?;
          steps.push(step);
        },
        Token::If => {
          self.next(); // IF
          let left = self.expect_ident()?;
          self.expect(&Token::EqEq)?;
          let right = self.expect_str()?;
          self.expect(&Token::Colon)?;
          let mut then_steps = Vec::new();
          while self.peek() != &Token::Else && self.peek() != &Token::On && self.peek() != &Token::Eof {
            match self.peek() {
              Token::Step => { then_steps.push(self.parse_step_assign()?); },
              Token::Notify | Token::Escalate | Token::Reserve | Token::Allocate | Token::Contract | Token::Record | Token::Transfer => { then_steps.push(self.parse_bare_effect()?); },
              Token::Stop => {
                self.next();
                let params = self.parse_params()?;
                then_steps.push(WorkflowStepDef::Stop { params });
              },
              _ => return Err(ParseError::new("E_PARSE", format!("expected STEP / bare effect in IF branch, found {:?}", self.peek()))),
            }
          }
          let mut else_steps = Vec::new();
          if self.peek() == &Token::Else {
            self.next(); // ELSE
            self.expect(&Token::Colon)?;
            while self.peek() != &Token::On && self.peek() != &Token::Eof {
              match self.peek() {
                Token::Stop => {
                  self.next();
                  let params = self.parse_params()?;
                  else_steps.push(WorkflowStepDef::Stop { params });
                },
                Token::Step => { else_steps.push(self.parse_step_assign()?); },
                Token::Notify | Token::Escalate | Token::Reserve | Token::Allocate | Token::Contract | Token::Record | Token::Transfer => { else_steps.push(self.parse_bare_effect()?); },
                _ => return Err(ParseError::new("E_PARSE", format!("expected STOP / STEP / bare effect in ELSE, found {:?}", self.peek()))),
              }
            }
          }
          steps.push(WorkflowStepDef::If { condition: Condition { left, right }, then_steps, else_steps });
        },
        Token::On => {
          self.next(); // ON
          let step_id = self.expect_ident()?;
          self.expect(&Token::Failed)?;
          self.expect(&Token::Colon)?;
          let mut comp_steps = Vec::new();
          while self.peek() != &Token::Eof {
            match self.peek() {
              Token::Compensate => {
                self.next();
                let name = self.expect_ident()?;
                comp_steps.push(WorkflowStepDef::Compensate { name });
              },
              Token::Step => { comp_steps.push(self.parse_step_assign()?); },
              Token::Notify | Token::Escalate | Token::Reserve | Token::Allocate | Token::Contract | Token::Record | Token::Transfer => { comp_steps.push(self.parse_bare_effect()?); },
              Token::Stop => {
                self.next();
                let params = self.parse_params()?;
                comp_steps.push(WorkflowStepDef::Stop { params });
              },
              _ => return Err(ParseError::new("E_PARSE", format!("expected COMPENSATE / STEP / bare effect in ON FAILED, found {:?}", self.peek()))),
            }
          }
          steps.push(WorkflowStepDef::OnFailed { step_id, steps: comp_steps });
        },
        Token::Compensate => {
          self.next();
          let name = self.expect_ident()?;
          steps.push(WorkflowStepDef::Compensate { name });
        },
        Token::Notify | Token::Escalate | Token::Reserve | Token::Allocate | Token::Contract | Token::Record | Token::Transfer => {
          let bare = self.parse_bare_effect()?;
          steps.push(bare);
        },
        Token::Stop => {
          self.next();
          let params = self.parse_params()?;
          steps.push(WorkflowStepDef::Stop { params });
        },
        other => return Err(ParseError::new("E_PARSE", format!("unexpected token in WORKFLOW: {other:?}"))),
      }
    }
    Ok(WorkflowDef { name, version, steps })
  }
}

fn decimal_to_minor(s: &str) -> Option<i64> {
  // "500.00" -> 50000, "500" -> 50000, "500.5" -> 50050
  let parts: Vec<&str> = s.split('.').collect();
  if parts.len() == 1 {
    let dollars: i64 = parts[0].parse().ok()?;
    Some(dollars.checked_mul(100)?)
  } else if parts.len() == 2 {
    let dollars: i64 = parts[0].parse().ok()?;
    let cents_str = parts[1];
    let cents: i64 = match cents_str.len() {
      0 => 0,
      1 => cents_str.parse::<i64>().ok()?.checked_mul(10)?,
      2 => cents_str.parse().ok()?,
      _ => {
        // More than 2 decimals: truncate to 2 (no rounding, explicit)
        cents_str[..2].parse().ok()?
      },
    };
    Some(dollars.checked_mul(100)?.checked_add(cents)?)
  } else {
    None
  }
}

/// Parse tokens into a program (LET subset).
///
/// # Errors
/// Returns `ParseError` on malformed input.
pub fn parse(tokens: &[Token]) -> Result<Program, ParseError> {
  // If first token is WORKFLOW, caller should use parse_workflow instead.
  // For backwards compat, LET programs still parse here.
  let mut program = Program::new(1);
  let mut p = Parser::new(tokens);
  while p.peek() != &Token::Eof {
    match p.peek() {
      Token::Let => {
        p.next();
        let name = p.expect_ident()?;
        p.expect(&Token::Equals)?;
        let value = match p.next() {
          Token::Int(v) => Expr::Literal(Literal::Int(v)),
          Token::Str(s) => Expr::Literal(Literal::Str(s)),
          other => return Err(ParseError::new("E_PARSE", format!("expected literal after =, found {other:?}"))),
        };
        // Optional semicolon
        if p.peek() == &Token::Semicolon { p.next(); }
        program.statements.push(Stmt::Let { name, value });
      },
      Token::Ident(name) => {
        let n = name.clone();
        p.next();
        program.statements.push(Stmt::Expr(Expr::Ident(n)));
      },
      Token::Workflow => {
        return Err(ParseError::new("E_PARSE", "use parse_workflow for WORKFLOW programs, not parse()"));
      },
      _ => {
        p.next();
      },
    }
  }
  Ok(program)
}

/// Parse tokens into a WORKFLOW definition (ALL CAPS DSL).
///
/// # Errors
/// Returns `ParseError` with code `E_PARSE` on malformed input.
pub fn parse_workflow(tokens: &[Token]) -> Result<WorkflowDef, ParseError> {
  let mut p = Parser::new(tokens);
  p.parse_workflow_inner()
}

#[cfg(test)]
mod tests {
  use super::{parse, parse_workflow};
  use entralith_lexer::{lex, Token};
  #[test]
  fn parses_let_int_caps() {
    let tokens = lex("LET X = 1;").expect("lex");
    let prog = parse(&tokens).expect("parse");
    assert_eq!(prog.statements.len(), 1);
    assert_eq!(tokens[0], Token::Let);
  }
  #[test]
  fn parses_workflow_release_payment() {
    let src = r#"WORKFLOW RELEASE_PAYMENT V1:
  STEP REQUEST = APPROVE(REQUIRES_ROLE = "FINANCE_APPROVER", TIMEOUT = "48H", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = "PAY-2026-001-RELEASE")
  STEP DECISION = AWAIT_APPROVAL(ID = REQUEST.ID, TIMEOUT = "48H")
  IF DECISION == "APPROVED":
    STEP TRANSFER = TRANSFER(AMOUNT = 500.00 USD, DESTINATION = "VENDOR-123")
  ELSE:
    STOP(OUTCOME = "REJECTED")
  ON TRANSFER FAILED:
    COMPENSATE RELEASE_HOLD
"#;
    let tokens = lex(src).expect("lex");
    let wf = parse_workflow(&tokens).expect("parse workflow");
    assert_eq!(wf.name, "RELEASE_PAYMENT");
    assert_eq!(wf.version, 1);
    assert_eq!(wf.steps.len(), 4); // REQUEST, DECISION, IF, ON FAILED
  }
  #[test]
  fn rejects_lowercase_workflow() {
    // Lexer already rejects lowercase, parser never sees it
    assert!(lex("workflow release_payment").is_err());
  }
  #[test]
  fn parses_notify_escalate_reserve_allocate_contract_record() {
    let src = r#"WORKFLOW PLAN_TO_FULFILL V1:
  STEP PLAN_APPROVAL = APPROVE(REQUIRES_ROLE = "OPERATIONS_MANAGER", TIMEOUT = "24H", AMOUNT = 2000.00 USD)
  STEP PLAN_DECISION = AWAIT_APPROVAL(ID = PLAN_APPROVAL.ID, TIMEOUT = "24H")
  IF PLAN_DECISION == "APPROVED":
    STEP RESERVE_STOCK = RESERVE(ITEM = "STEEL-001", QUANTITY = 100, WAREHOUSE = "WH-01")
    STEP ALLOCATE_CAPACITY = ALLOCATE(BUDGET = "CAPACITY-Q1", AMOUNT = 2000.00 USD, PROJECT = "PRODUCTION-01")
    STEP SHIP = TRANSFER(AMOUNT = 2000.00 USD, DESTINATION = "CUST-789")
    STEP NOTIF_SHIPPED = NOTIFY(TO = "CUST-789", CHANNEL = "EMAIL", MESSAGE = "ORDER_SHIPPED")
    STEP FULFILL_RECORD = RECORD(LEDGER = "FULFILLMENT", AMOUNT = 2000.00 USD, PERIOD = "2026-12")
    STEP ESC = ESCALATE(TO = "OPS_MANAGER", REASON = "DELAY")
    STEP LAUNCH_CONTRACT = CONTRACT(CUSTOMER = "CUST-789", AMOUNT = 2000.00 USD, TERMS = "NET_30")
  ELSE:
    STOP(OUTCOME = "REJECTED")
  ON SHIP FAILED:
    COMPENSATE RELEASE_SHIPMENT
"#;
    let tokens = lex(src).expect("lex");
    let wf = parse_workflow(&tokens).expect("parse workflow");
    assert_eq!(wf.name, "PLAN_TO_FULFILL");
    // Top-level: APPROVE, AWAIT, IF, ON FAILED = 4
    assert_eq!(wf.steps.len(), 4);
  }
}

// --- GPL PARSER (DOMAIN / FUNCTION / LET / IF / LOOP) ---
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
      Token::CallExternal => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "CALL_EXTERNAL".to_string(), params })
      },
      Token::Auth => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "AUTH".to_string(), params })
      },
      Token::RateLimit => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "RATE_LIMIT".to_string(), params })
      },
      Token::PublicEndpoint => {
        let params = self.parse_gpl_params()?;
        Ok(GplExpr::Effect { name: "PUBLIC_ENDPOINT".to_string(), params })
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
    assert_eq!(prog.body.len(), 4); // LET TOTAL + IF + LOOP + RETURN = 4
  }
  #[test]
  fn parses_gpl_effect_field() {
    let src = "DOMAIN FINANCE:\n  LET A = APPROVE(REQUIRES_ROLE = \"FINANCE_APPROVER\", TIMEOUT = \"48H\", AMOUNT = 500.00 USD, IDEMPOTENCY_KEY = \"PAY-001\")\n  LET D = AWAIT_APPROVAL(ID = A.APPROVAL_ID, TIMEOUT = \"48H\")\n  RETURN D\n";
    let tokens = lex(src).expect("lex");
    let prog = parse_gpl(&tokens).expect("parse gpl");
    assert_eq!(prog.body.len(), 3);
  }
}

