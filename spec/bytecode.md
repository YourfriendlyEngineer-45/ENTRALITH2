# Bytecode Spec - v0.1.0

## Header
magic, version, checksum, program version.

## Opcodes
| Opcode | Encoding | Stack effect | Fuel | Errors |
| --- | --- | --- | --- | --- |
| NOP | 0x00 | - | 1 | none |
| LOAD_CONST | 0x01 + u16 index | push 1 | 2 | E_BAD_CONST_INDEX |
| HALT | 0xFF | - | 1 | none |
| NOTIFY | 0x10 | - | 3 | E_NOTIFY_FAILED |
| ESCALATE | 0x11 | - | 5 | none |
| RESERVE | 0x12 | - | 8 | E_RESERVE_FAILED |
| ALLOCATE | 0x13 | - | 8 | E_ALLOCATE_FAILED |
| CONTRACT | 0x14 | - | 8 | E_CONTRACT_FAILED |
| RECORD | 0x15 | - | 4 | E_RECORD_FAILED |

Add every new opcode here before implementing it in crates/vm/src/opcode.rs.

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

