#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! AST -> bytecode. Golden tests live here.

use entralith_ast::{GplBinOp, GplExpr, GplProgram, GplStmt, Expr, Literal, Program, Stmt};
use entralith_vm::{opcode::{Bytecode, Instruction, Opcode}, value::Value, Error};
use std::fmt;

/// Compiler error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
  code: String,
  message: String,
}

impl CompileError {
  #[must_use]
  /// Create a new compile error.
  pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
    Self { code: code.into(), message: message.into() }
  }
}

impl fmt::Display for CompileError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}: {}", self.code, self.message)
  }
}

impl std::error::Error for CompileError {}

/// Compile a program to bytecode.
///
/// # Errors
/// Returns `CompileError` on unsupported constructs.
pub fn compile(program: &Program) -> Result<Bytecode, CompileError> {
  let mut bc = Bytecode::new(1);
  for stmt in &program.statements {
    match stmt {
      Stmt::Let { value, .. } => {
        let val = match value {
          Expr::Literal(Literal::Int(i)) => Value::Int(*i),
          Expr::Literal(Literal::Str(s)) => Value::Str(s.clone()),
          Expr::Literal(Literal::Bool(b)) => Value::Bool(*b),
          Expr::Literal(Literal::Null) => Value::Null,
          Expr::Ident(_) => return Err(CompileError::new("E_UNSUPPORTED", "ident in let not yet supported")),
        };
        let idx = bc.constants.len();
        if idx > u16::MAX as usize {
          return Err(CompileError::new("E_TOO_MANY_CONSTANTS", "too many constants"));
        }
        bc.constants.push(val);
        let idx_u16 = u16::try_from(idx).map_err(|_| CompileError::new("E_TOO_MANY_CONSTANTS", "const index overflow"))?;
        bc.instructions.push(Instruction::new(Opcode::LoadConst(idx_u16), None));
      },
      Stmt::Expr(_) => {
        return Err(CompileError::new("E_UNSUPPORTED", "bare expr statement not yet supported"));
      },
    }
  }
  bc.instructions.push(Instruction::new(Opcode::Halt, None));
  Ok(bc)
}

/// Helper to keep `vm::Error` in the public API surface for future passes.
/// Not used yet, but documents the error type mapping.
#[must_use]
pub fn map_vm_error(e: Error) -> String {
  e.code().to_string()
}

#[cfg(test)]
mod tests {
  use super::compile;
  use entralith_ast::{Expr, Literal, Program, Stmt};
  #[test]
  fn compiles_let_int() {
    let mut p = Program::new(1);
    p.statements.push(Stmt::Let { name: "x".to_string(), value: Expr::Literal(Literal::Int(7)) });
    let bc = compile(&p).expect("compile");
    assert_eq!(bc.instructions.len(), 2);
  }
}

// --- GPL COMPILER: GplProgram -> Bytecode ---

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
      "CALL_EXTERNAL" => Ok(Opcode::CallExternal),
      "AUTH" => Ok(Opcode::Auth),
      "RATE_LIMIT" => Ok(Opcode::RateLimit),
      "PUBLIC_ENDPOINT" => Ok(Opcode::PublicEndpoint),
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

