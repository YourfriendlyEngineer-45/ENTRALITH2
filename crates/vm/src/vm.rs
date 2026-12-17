//! Deterministic interpreter. No IO, no time, no randomness inside.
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
