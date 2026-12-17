//! Effect-yielding VM. Single path: GPL + DSL bytecode run here.
//! Pure programs use Vm::run, which delegates to EffectVm. Effect programs
//! use EffectVm::run_until_effect + resume.

use crate::{
  effect::{EffectRequest, EffectResponse, VmOutcome},
  error::Error,
  fuel::Fuel,
  opcode::{Bytecode, Opcode},
  value::Value,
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

  fn do_ret(&mut self, _offset: usize) -> Result<Option<VmOutcome>, Error> {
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

  fn do_effect(&mut self, _offset: usize, effect: &str, step_id: &str) -> Result<Option<VmOutcome>, Error> {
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
      Opcode::CallExternal => self.do_effect(offset, "call_external", "call_external"),
      Opcode::Auth => self.do_effect(offset, "auth", "auth"),
      Opcode::RateLimit => self.do_effect(offset, "rate_limit", "rate_limit"),
      Opcode::PublicEndpoint => self.do_effect(offset, "public_endpoint", "public_endpoint"),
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
