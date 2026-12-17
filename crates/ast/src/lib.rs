#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! AST types only. No parsing, no checking, no execution.

/// A literal value in source code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
  /// Null variant.
  Null,
  /// Bool variant.
  Bool(bool),
  /// Int variant.
  Int(i64),
  /// Str variant.
  Str(String),
}

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
  /// Literal variant.
  Literal(Literal),
  /// Ident variant.
  Ident(String),
}

/// A statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
  /// Let variant.
  Let {
    /// Name field.
    name: String,
    /// Value field.
    value: Expr,
  },
  /// Expr variant.
  Expr(Expr),
}

/// A program. Serializable, printable, diffable, replayable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
  /// Version field.
  pub version: u32,
  /// Statements field.
  pub statements: Vec<Stmt>,
}

impl Program {
  /// Create an empty program for the given language version.
  #[must_use]
  pub fn new(version: u32) -> Self {
    Self { version, statements: Vec::new() }
  }
}

// --- Workflow DSL (ALL CAPS) ---

/// A param value in a WORKFLOW step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgValue {
  /// Str variant.
  Str(String),
  /// Int variant.
  Int(i64),
  /// Decimal variant.
  Decimal(String),
  /// Ident variant.
  Ident(String),
  /// Ref variant.
  Ref {
    /// Step field.
    step: String,
    /// Field field.
    field: String,
  },
  /// Amount variant.
  Amount {
    /// Minor field.
    minor: i64,
    /// Currency field.
    currency: String,
  },
}

/// One named param: REQUIRES_ROLE = "FINANCE_APPROVER"
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
  /// Name field.
  pub name: String,
  /// Value field.
  pub value: ArgValue,
}

/// A condition: DECISION == "APPROVED"
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
  /// Left field.
  pub left: String,
  /// Right field.
  pub right: String,
}

/// One step in a WORKFLOW definition.
/// Covers all 7 Domains: PEOPLE (APPROVE), FINANCE (TRANSFER, RECORD),
/// OPERATIONS (STEP, IF, ON FAILED), COMMERCIAL (CONTRACT),
/// CUSTOMER (NOTIFY, CONTRACT), SUPPLY (RESERVE, ALLOCATE),
/// GOVERNANCE (ESCALATE, COMPENSATE, STOP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowStepDef {
  /// Approve variant.
  Approve {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// AwaitApproval variant.
  AwaitApproval {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Transfer variant.
  Transfer {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Notify variant.
  Notify {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Escalate variant.
  Escalate {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Reserve variant.
  Reserve {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Allocate variant.
  Allocate {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Contract variant.
  Contract {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Record variant.
  Record {
    /// Id field.
    id: String,
    /// Params field.
    params: Vec<Param>,
  },
  /// Stop variant.
  Stop {
    /// Params field.
    params: Vec<Param>,
  },
  /// Compensate variant.
  Compensate {
    /// Name field.
    name: String,
  },
  /// If variant.
  If {
    /// Condition field.
    condition: Condition,
    /// Then steps field.
    then_steps: Vec<WorkflowStepDef>,
    /// Else steps field.
    else_steps: Vec<WorkflowStepDef>,
  },
  /// OnFailed variant.
  OnFailed {
    /// Step id field.
    step_id: String,
    /// Steps field.
    steps: Vec<WorkflowStepDef>,
  },
}

/// A WORKFLOW definition. Parsed from .entl file. ALL CAPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowDef {
  /// Name field.
  pub name: String,
  /// Version field.
  pub version: u32,
  /// Steps field.
  pub steps: Vec<WorkflowStepDef>,
}

// --- GPL (DOMAIN / FUNCTION / LET / IF / LOOP) - ALL CAPS ---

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

