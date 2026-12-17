#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Tokens only. No parsing logic here.
//! SYNTAX IS ALL CAPS. Lowercase outside strings/comments is rejected.
//! See AGENTS.md 14 and spec/language.md.

use std::fmt;

/// A token produced by the lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
  /// Workflow variant.
  Workflow,
  /// Step variant.
  Step,
  /// Approve variant.
  Approve,
  /// AwaitApproval variant.
  AwaitApproval,
  /// Transfer variant.
  Transfer,
  /// Notify variant.
  Notify,
  /// Escalate variant.
  Escalate,
  /// Reserve variant.
  Reserve,
  /// Allocate variant.
  Allocate,
  /// Contract variant.
  Contract,
  /// Record variant.
  Record,
  /// Compensate variant.
  Compensate,
  /// CALL_EXTERNAL effect.
  CallExternal,
  /// AUTH effect.
  Auth,
  /// RATE_LIMIT effect.
  RateLimit,
  /// PUBLIC_ENDPOINT effect.
  PublicEndpoint,
  /// If variant.
  If,
  /// Else variant.
  Else,
  /// On variant.
  On,
  /// Failed variant.
  Failed,
  /// Stop variant.
  Stop,
  /// Let variant.
  Let,
  /// DOMAIN keyword.
  Domain,
  /// FUNCTION keyword.
  Function,
  /// RETURN keyword.
  Return,
  /// LOOP keyword.
  Loop,
  /// BREAK keyword.
  Break,
  /// END keyword.
  End,
  /// TRUE literal.
  True,
  /// FALSE literal.
  False,
  /// AND operator.
  And,
  /// OR operator.
  Or,
  /// NOT operator.
  Not,
  /// + operator.
  Plus,
  /// - operator.
  Minus,
  /// * operator.
  Star,
  /// / operator.
  Slash,
  /// > operator.
  Gt,
  /// < operator.
  Lt,
  /// >= operator.
  Gte,
  /// <= operator.
  Lte,
  /// != operator.
  Neq,
  /// Ident variant.
  Ident(String),
  /// Int variant.
  Int(i64),
  /// Decimal variant.
  Decimal(String),
  /// Str variant.
  Str(String),
  /// Equals variant.
  Equals,
  /// EqEq variant.
  EqEq,
  /// Colon variant.
  Colon,
  /// Comma variant.
  Comma,
  /// Dot variant.
  Dot,
  /// Semicolon variant.
  Semicolon,
  /// LParen variant.
  LParen,
  /// RParen variant.
  RParen,
  /// Eof variant.
  Eof,
}

/// Error type for lexing. No string-only errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
  message: String,
  position: usize,
}

impl LexError {
  /// Create a new lex error.
  #[must_use]
  pub fn new(message: impl Into<String>, position: usize) -> Self {
    Self { message: message.into(), position }
  }
}

impl fmt::Display for LexError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "lex error at {}: {}", self.position, self.message)
  }
}

impl std::error::Error for LexError {}

/// Lex source text into tokens.
///
/// # Errors
/// Returns `LexError` on lowercase syntax, unterminated string, or unexpected character.
pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
  let mut tokens = Vec::new();
  let mut chars = source.char_indices().peekable();
  while let Some((pos, ch)) = chars.next() {
    match ch {
      ' ' | '\t' | '\n' | '\r' => {},
      '#' => {
        // Comment to end of line. Lowercase allowed in comments.
        while let Some((_, c)) = chars.peek() {
          if *c == '\n' { break; }
          chars.next();
        }
      },
      '=' => {
        if let Some((_, '=')) = chars.peek() {
          chars.next();
          tokens.push(Token::EqEq);
        } else {
          tokens.push(Token::Equals);
        }
      },
      ':' => tokens.push(Token::Colon),
      '+' => tokens.push(Token::Plus),
      '-' => tokens.push(Token::Minus),
      '*' => tokens.push(Token::Star),
      '/' => tokens.push(Token::Slash),
      '>' => {
        if let Some((_, '=')) = chars.peek() {
          chars.next();
          tokens.push(Token::Gte);
        } else {
          tokens.push(Token::Gt);
        }
      },
      '<' => {
        if let Some((_, '=')) = chars.peek() {
          chars.next();
          tokens.push(Token::Lte);
        } else {
          tokens.push(Token::Lt);
        }
      },
      '!' => {
        if let Some((_, '=')) = chars.peek() {
          chars.next();
          tokens.push(Token::Neq);
        } else {
          tokens.push(Token::Not);
        }
      },
      ',' => tokens.push(Token::Comma),
      '.' => tokens.push(Token::Dot),
      ';' => tokens.push(Token::Semicolon),
      '(' => tokens.push(Token::LParen),
      ')' => tokens.push(Token::RParen),
      '"' => {
        let mut s = String::new();
        let mut closed = false;
        for (_, c) in chars.by_ref() {
          if c == '"' { closed = true; break; }
          s.push(c);
        }
        if !closed {
          return Err(LexError::new("unterminated string", pos));
        }
        tokens.push(Token::Str(s));
      },
      '0'..='9' => {
        let mut num = String::new();
        num.push(ch);
        let mut is_decimal = false;
        while let Some((_, c)) = chars.peek() {
          if c.is_ascii_digit() { num.push(*c); chars.next(); }
          else if *c == '.' {
            // Peek ahead: if next after dot is digit, it is a decimal
            // Clone iterator to check
            let mut clone = chars.clone();
            clone.next(); // dot
            if let Some((_, nd)) = clone.peek() {
              if nd.is_ascii_digit() { is_decimal = true; num.push('.'); chars.next(); } else { break; }
            } else { break; }
          } else { break; }
        }
        if is_decimal {
          tokens.push(Token::Decimal(num));
        } else {
          let value = num.parse::<i64>().map_err(|_| LexError::new("bad integer", pos))?;
          tokens.push(Token::Int(value));
        }
      },
      'A'..='Z' | '_' => {
        let mut ident = String::new();
        ident.push(ch);
        while let Some((_, c)) = chars.peek() {
          if c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_' { ident.push(*c); chars.next(); } else { break; }
        }
        match ident.as_str() {
          "WORKFLOW" => tokens.push(Token::Workflow),
          "STEP" => tokens.push(Token::Step),
          "APPROVE" => tokens.push(Token::Approve),
          "AWAIT_APPROVAL" => tokens.push(Token::AwaitApproval),
          "TRANSFER" => tokens.push(Token::Transfer),
          "NOTIFY" => tokens.push(Token::Notify),
          "ESCALATE" => tokens.push(Token::Escalate),
          "RESERVE" => tokens.push(Token::Reserve),
          "ALLOCATE" => tokens.push(Token::Allocate),
          "CONTRACT" => tokens.push(Token::Contract),
          "RECORD" => tokens.push(Token::Record),
          "COMPENSATE" => tokens.push(Token::Compensate),
          "CALL_EXTERNAL" => tokens.push(Token::CallExternal),
          "AUTH" => tokens.push(Token::Auth),
          "RATE_LIMIT" => tokens.push(Token::RateLimit),
          "PUBLIC_ENDPOINT" => tokens.push(Token::PublicEndpoint),
          "IF" => tokens.push(Token::If),
          "ELSE" => tokens.push(Token::Else),
          "ON" => tokens.push(Token::On),
          "FAILED" => tokens.push(Token::Failed),
          "STOP" => tokens.push(Token::Stop),
          "LET" => tokens.push(Token::Let),
          "DOMAIN" => tokens.push(Token::Domain),
          "FUNCTION" => tokens.push(Token::Function),
          "RETURN" => tokens.push(Token::Return),
          "LOOP" => tokens.push(Token::Loop),
          "BREAK" => tokens.push(Token::Break),
          "END" => tokens.push(Token::End),
          "TRUE" => tokens.push(Token::True),
          "FALSE" => tokens.push(Token::False),
          "AND" => tokens.push(Token::And),
          "OR" => tokens.push(Token::Or),
          "NOT" => tokens.push(Token::Not),
          _ => tokens.push(Token::Ident(ident)),
        }
      },
      'a'..='z' => {
        return Err(LexError::new(
          format!("syntax must be ALL CAPS, found lowercase '{ch}'. Use WORKFLOW, STEP, APPROVE, etc. See AGENTS.md 14"),
          pos,
        ));
      },
      _ => return Err(LexError::new(format!("unexpected character: {ch}"), pos)),
    }
  }
  tokens.push(Token::Eof);
  Ok(tokens)
}

#[cfg(test)]
mod tests {
  use super::{lex, Token};
  #[test]
  fn lexes_let_caps() {
    let tokens = lex("LET X = 1;").expect("lex should succeed");
    assert_eq!(tokens[0], Token::Let);
    assert_eq!(tokens[1], Token::Ident("X".to_string()));
  }
  #[test]
  fn rejects_lowercase() {
    assert!(lex("let x = 1;").is_err());
    assert!(lex("workflow release_payment").is_err());
  }
  #[test]
  fn lexes_workflow_header() {
    let tokens = lex("WORKFLOW RELEASE_PAYMENT V1:").expect("lex");
    assert_eq!(tokens[0], Token::Workflow);
    assert_eq!(tokens[1], Token::Ident("RELEASE_PAYMENT".to_string()));
    assert_eq!(tokens[2], Token::Ident("V1".to_string()));
    assert_eq!(tokens[3], Token::Colon);
  }
  #[test]
  fn rejects_unterminated_string() {
    assert!(lex("\"abc").is_err());
  }
  #[test]
  fn lexes_decimal_and_currency() {
    let tokens = lex("AMOUNT = 500.00 USD").expect("lex");
    assert_eq!(tokens[2], Token::Decimal("500.00".to_string()));
    assert_eq!(tokens[3], Token::Ident("USD".to_string()));
  }
  #[test]
  fn allows_lowercase_in_string_and_comment() {
    let tokens = lex("# hello lowercase\nLET X = \"hello lowercase\";").expect("lex");
    assert_eq!(tokens[0], Token::Let);
  }
}

#[cfg(test)]
mod gpl_tests {
  use super::{lex, Token};
  #[test]
  fn lexes_gpl_tokens() {
    let t = lex("DOMAIN FINANCE: FUNCTION CALC_TAX(X): RETURN X * 10 / 100 END").expect("lex");
    assert!(t.contains(&Token::Domain));
    assert!(t.contains(&Token::Function));
    assert!(t.contains(&Token::Return));
    assert!(t.contains(&Token::Star));
    assert!(t.contains(&Token::Slash));
    assert!(t.contains(&Token::End));
  }
  #[test]
  fn lexes_gpl_comparisons() {
    let t = lex("IF X >= 1 AND X != 2 OR NOT TRUE:").expect("lex");
    assert!(t.contains(&Token::Gte));
    assert!(t.contains(&Token::And));
    assert!(t.contains(&Token::Neq));
    assert!(t.contains(&Token::Or));
    assert!(t.contains(&Token::Not));
    assert!(t.contains(&Token::True));
  }
  #[test]
  fn lexes_loop_break() {
    let t = lex("LOOP X < 10: BREAK END").expect("lex");
    assert!(t.contains(&Token::Loop));
    assert!(t.contains(&Token::Break));
    assert!(t.contains(&Token::Lt));
  }
}
