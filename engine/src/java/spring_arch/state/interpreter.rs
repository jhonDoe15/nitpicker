//! `state/flow/FlowInterpreter.java` and `Instructions.java`: the frame analysis interpreter that follows request
//! data and object identities through one method and records its stores, calls, lambdas and returns.
mod calls;

use super::super::super::bytecode::analysis::{Analysed, Frame, Interpreter};
use super::super::super::bytecode::class::{ACC_STATIC, Method};
use super::super::super::bytecode::code::opcodes::{
    ANEWARRAY, ARETURN, ATHROW, CHECKCAST, D2L, DADD, DALOAD, DCONST_0, DCONST_1, DDIV, DMUL, DNEG, DREM, DSUB, F2D,
    F2L, GETFIELD, GETSTATIC, I2D, I2L, IALOAD, IF_ACMPNE, IF_ICMPEQ, IFEQ, IFLE, IFNONNULL, IFNULL, L2D, LADD, LALOAD,
    LAND, LCONST_0, LCONST_1, LDC, LDIV, LMUL, LNEG, LOR, LREM, LSHL, LSHR, LSUB, LUSHR, LXOR, MONITORENTER,
    MONITOREXIT, NEW, NEWARRAY, PUTFIELD, PUTSTATIC, SALOAD, TABLESWITCH,
};
use super::super::super::bytecode::code::{Insn, Operand, TryCatch};
use super::super::super::bytecode::descriptor;
use super::super::super::bytecode::pool::{Const, Member};
use super::flow::aliases::{self, Holder};
use super::flow::{ARG, Flow, Ids, MethodFlow, NEW as CREATED, OUTER, SELF, SOURCE, id};
use super::flows::Flows;
use calls::Invoked;
use std::collections::HashMap;

const VALUES: [&str; 8] = [
    "Ljava/lang/Boolean;",
    "Ljava/lang/Byte;",
    "Ljava/lang/Character;",
    "Ljava/lang/Short;",
    "Ljava/lang/Integer;",
    "Ljava/lang/Long;",
    "Ljava/lang/Float;",
    "Ljava/lang/Double;",
];
const DOUBLE_WORDS: [u8; 30] = [
    LALOAD, DALOAD, LADD, DADD, LSUB, DSUB, LMUL, DMUL, LDIV, DDIV, LREM, DREM, LSHL, LSHR, LUSHR, LAND, LOR, LXOR,
    LNEG, DNEG, I2L, I2D, L2D, F2L, F2D, D2L, LCONST_0, LCONST_1, DCONST_0, DCONST_1,
];

/// The spilled locals of a Kotlin coroutine by continuation field name, kept over the passes of one method.
pub type Spilled = HashMap<String, Ids>;

pub struct FlowInterpreter<'f, 'a> {
    flow: MethodFlow,
    flows: &'f mut Flows<'a>,
    spilled: &'f mut Spilled,
    spilled_grew: bool,
    new_types: HashMap<String, String>,
    bound_receivers: HashMap<String, Ids>,
    bound_names: HashMap<String, String>,
    argument_of_local: Vec<usize>,
}

fn size_of(opcode: u8) -> u8 {
    if DOUBLE_WORDS.contains(&opcode) { 2 } else { 1 }
}

fn holds_data(desc: &str, flows: &Flows) -> bool {
    let object = desc.strip_prefix('L').and_then(|rest| rest.strip_suffix(';'));
    (object.is_some() || desc.starts_with('['))
        && !VALUES.contains(&desc)
        && !object.is_some_and(|name| flows.is_enum(name))
}

/// `Type.getType(desc).getInternalName()` of an object type.
fn internal_name(desc: &str) -> &str {
    desc.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(desc)
}

fn one(found: impl Into<String>) -> Ids {
    Ids::from([id(found)])
}

impl<'f, 'a> FlowInterpreter<'f, 'a> {
    pub fn new(method: &Method, flow: MethodFlow, flows: &'f mut Flows<'a>, spilled: &'f mut Spilled) -> Self {
        let max_locals = method.code.as_ref().map_or(0, |code| usize::from(code.max_locals));
        let mut argument_of_local = vec![0; max_locals.max(1) + 2];
        let (mut local, mut argument) = (0, 0);
        if method.access & ACC_STATIC == 0 {
            argument_of_local[local] = argument;
            local += 1;
            argument += 1;
        }
        for kind in descriptor::arguments(&method.desc) {
            if local < argument_of_local.len() {
                argument_of_local[local] = argument;
                argument += 1;
            }
            local += usize::from(descriptor::size(kind));
        }
        FlowInterpreter {
            flow,
            flows,
            spilled,
            spilled_grew: false,
            new_types: HashMap::new(),
            bound_receivers: HashMap::new(),
            bound_names: HashMap::new(),
            argument_of_local,
        }
    }

    /// The method's flow and whether a spilled coroutine field gained taint in this pass.
    pub fn finish(self) -> (MethodFlow, bool) {
        (self.flow, self.spilled_grew)
    }

    fn stateful(&self) -> impl Fn(&str) -> bool + '_ {
        |name: &str| self.flows.is_stateful(name)
    }

    /// What a field read or write through a value with these aliases reaches.
    fn field_of(&self, alias: &Ids, field: &Member) -> Ids {
        let holder = Holder {
            owner: &field.owner,
            stateful: &self.stateful(),
        };
        holder.field_of(alias, &field.name)
    }

    fn created(at: usize) -> Flow {
        let made = format!("{CREATED}{at}");
        Flow::new(1, one(made.clone()), one(made))
    }
}

impl Interpreter for FlowInterpreter<'_, '_> {
    type Value = Flow;

    fn new_value(&mut self, kind: Option<&str>) -> Flow {
        Flow::of(kind.map_or(1, descriptor::size))
    }

    fn new_parameter_value(&mut self, instance_method: bool, local: usize, kind: &str) -> Flow {
        let argument = format!("{ARG}{}", self.argument_of_local.get(local).copied().unwrap_or(0));
        let alias = if instance_method && local == 0 {
            Ids::from([id(SELF), id(argument.clone())])
        } else {
            one(argument.clone())
        };
        Flow::new(descriptor::size(kind), one(argument), alias)
    }

    fn new_exception_value(&mut self, _block: &TryCatch, _handler: &Frame<Flow>, _kind: &str) -> Flow {
        Flow::of(1)
    }

    fn new_operation(&mut self, at: usize, insn: &Insn) -> Analysed<Flow> {
        Ok(match (insn.opcode, &insn.operand) {
            (NEW, Operand::Type(kind)) => {
                self.new_types.insert(format!("{CREATED}{at}"), kind.to_string());
                Self::created(at)
            }
            (GETSTATIC, Operand::Field(field)) => Flow::new(
                descriptor::size(&field.desc),
                Ids::new(),
                Ids::from([aliases::static_field(&field.owner, &field.name)]),
            ),
            (LDC, Operand::Ldc(constant)) => {
                Flow::of(1 + u8::from(matches!(constant, Const::Long(_) | Const::Double(_))))
            }
            (opcode, _) => Flow::of(size_of(opcode)),
        })
    }

    fn copy_operation(&mut self, _at: usize, _insn: &Insn, value: &Flow) -> Analysed<Flow> {
        Ok(value.clone())
    }

    fn unary_operation(&mut self, at: usize, insn: &Insn, value: &Flow) -> Analysed<Flow> {
        let opcode = insn.opcode;
        if let (GETFIELD, Operand::Field(field)) = (opcode, &insn.operand) {
            let size = descriptor::size(&field.desc);
            if self.flows.is_continuation(&field.owner) {
                return Ok(Flow::tainted(
                    size,
                    self.spilled.get(&*field.name).cloned().unwrap_or_default(),
                ));
            }
            if field.name.starts_with("this$") && value.alias().contains(SELF) {
                return Ok(Flow::new(
                    1,
                    value.taint().clone(),
                    one(format!("{OUTER}{}", internal_name(&field.desc))),
                ));
            }
            let fields = self.field_of(value.alias(), field);
            return Ok(Flow::new(size, value.taint().clone(), fields));
        }
        if let (PUTSTATIC, Operand::Field(field)) = (opcode, &insn.operand) {
            if holds_data(&field.desc, self.flows) {
                self.flow.store(
                    at.to_string(),
                    "=",
                    &Ids::from([aliases::static_field(&field.owner, &field.name)]),
                    value.taint(),
                );
            }
            return Ok(Flow::of(1));
        }
        Ok(match opcode {
            NEWARRAY | ANEWARRAY => Self::created(at),
            CHECKCAST => value.clone(),
            IFEQ..=IFLE | TABLESWITCH..=ARETURN | ATHROW | MONITORENTER | MONITOREXIT | IFNULL | IFNONNULL => {
                Flow::of(1)
            }
            _ => Flow::tainted(size_of(opcode), value.taint().clone()),
        })
    }

    fn binary_operation(&mut self, at: usize, insn: &Insn, first: &Flow, second: &Flow) -> Analysed<Flow> {
        let opcode = insn.opcode;
        if let (PUTFIELD, Operand::Field(field)) = (opcode, &insn.operand) {
            if self.flows.is_continuation(&field.owner) {
                let held = self.spilled.entry(field.name.to_string()).or_default();
                let before = held.len();
                held.extend(second.taint().iter().cloned());
                self.spilled_grew |= held.len() != before;
            } else if holds_data(&field.desc, self.flows) {
                let targets = self.field_of(first.alias(), field);
                self.flow.store(at.to_string(), "=", &targets, second.taint());
            }
            return Ok(Flow::of(1));
        }
        Ok(match opcode {
            IALOAD..=SALOAD => Flow {
                size: size_of(opcode),
                sets: first.sets.clone(),
            },
            IF_ICMPEQ..=IF_ACMPNE => Flow::of(1),
            _ => Flow::tainted(size_of(opcode), first.taint().union(second.taint()).cloned().collect()),
        })
    }

    fn ternary_operation(&mut self, at: usize, _insn: &Insn, values: [&Flow; 3]) -> Analysed<Flow> {
        self.flow
            .store(at.to_string(), "[]", values[0].alias(), values[2].taint());
        Ok(Flow::of(1))
    }

    fn nary_operation(&mut self, at: usize, insn: &Insn, values: &[Flow]) -> Analysed<Flow> {
        Ok(match &insn.operand {
            Operand::MultiNewArray { .. } => Self::created(at),
            Operand::Dynamic(call) => self.dynamic(at, call, values),
            Operand::Method(member) => self.invoke(&Invoked {
                at,
                opcode: insn.opcode,
                member,
                values,
            }),
            _ => Flow::of(1),
        })
    }

    fn return_operation(&mut self, _at: usize, _insn: &Insn, value: &Flow, _expected: Option<&Flow>) -> Analysed<()> {
        self.flow
            .returns
            .extend(value.alias().iter().filter(|found| aliases::returnable(found)).cloned());
        self.flow
            .return_sources
            .extend(value.taint().iter().filter(|found| found.starts_with(SOURCE)).cloned());
        Ok(())
    }

    fn merge(&mut self, first: &Flow, second: &Flow) -> Flow {
        first.merge(second)
    }
}
