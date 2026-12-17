#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

//! Deterministic VM: Value, Error, Opcode, Fuel, interpreter.
//! No IO. No system time. No unseeded randomness. No threads.

pub mod effect;
pub mod effect_vm;
pub mod error;
pub mod fuel;
pub mod opcode;
pub mod value;
pub mod vm;

pub use effect::{AuditEvent, EffectRequest, EffectResponse, VmOutcome};
pub use effect_vm::EffectVm;
pub use error::Error;
pub use fuel::Fuel;
pub use opcode::{Bytecode, Instruction, Opcode};
pub use value::{Date, Decimal, Money, Value, WorkflowId};
pub use vm::{RuntimeInputs, Vm};
