//! Bytecode opcodes. Spec lives in spec/bytecode.md.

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
  /// Yield call_external effect. No raw fetch. Host resolves it.
  CallExternal,
  /// Yield auth effect.
  Auth,
  /// Yield rate_limit effect.
  RateLimit,
  /// Yield public_endpoint effect.
  PublicEndpoint,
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
      Self::CallExternal => 10,
      Self::Auth => 5,
      Self::RateLimit => 3,
      Self::PublicEndpoint => 3,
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
      Self::MakeMap(n) => 1 - ((*n as i32) * 2),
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
      Self::CallExternal => 0,
      Self::Auth => 0,
      Self::RateLimit => 0,
      Self::PublicEndpoint => 0,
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
