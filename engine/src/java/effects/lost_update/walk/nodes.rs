use super::super::values::{Step, Value};
use super::{Function, Site, Walk};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, ANEWARRAY, ARETURN, CHECKCAST, DADD, DCONST_1, DDIV, DNEG, DSUB, DUP, DUP_X1, DUP2_X1, DUP2_X2,
    FCONST_0, GETFIELD, GETSTATIC, I2L, I2S, IADD, IALOAD, IASTORE, ICONST_0, ICONST_5, ICONST_M1, IMUL, INEG, IRETURN,
    ISUB, LCONST_0, LCONST_1, MONITORENTER, NEW, NEWARRAY, PUTFIELD, SALOAD, SASTORE,
};
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::is_load;
use std::rc::Rc;
use std::sync::Arc;

fn constant(value: &Const) -> Value {
    match value {
        Const::Int(number) => Value::Int(i64::from(*number)),
        Const::Long(number) => Value::Int(*number),
        Const::Float(number) => Value::Constant(Arc::from(number.to_string())),
        Const::Double(number) => Value::Constant(Arc::from(number.to_string())),
        Const::Text(text) => Value::Text(text.clone()),
        Const::Class(name) => Value::Class(name.clone()),
        _ => Value::Unknown,
    }
}

impl Walk<'_> {
    fn value(&self, frame: usize, sources: Sources<'_>) -> Value {
        let values = &self.frames[frame].values;
        Value::any(
            sources
                .iter()
                .filter_map(|source| values.get(*source as usize).cloned().flatten()),
        )
    }

    fn top(&self, frame: usize, flow: &MethodFlow, index: usize) -> Value {
        flow.top(index)
            .map_or(Value::Unknown, |sources| self.value(frame, sources))
    }

    fn local(&self, frame: usize, flow: &MethodFlow, index: usize, slot: u32) -> Value {
        match flow.local(index) {
            Some([]) => self.frames[frame].slots.get(&slot).cloned().unwrap_or(Value::Unknown),
            Some(sources) => self.value(frame, sources),
            None => Value::Unknown,
        }
    }

    pub(super) fn walk(&mut self, frame: usize) {
        let flow = self.frames[frame].flow.clone();
        self.steps += flow.len();
        self.frames[frame].values = vec![None; flow.len()];
        for index in 0..flow.len() {
            if self.steps > super::MOST_STEPS || self.has_nothing_to_find() {
                return;
            }
            if flow.reached(index)
                && let Some(value) = self.node(frame, &flow, index)
            {
                self.frames[frame].values[index] = Some(value);
            }
        }
    }

    fn node(&mut self, frame: usize, flow: &Rc<MethodFlow>, index: usize) -> Option<Value> {
        let insn = flow.insn(index)?;
        let at = Site { frame, index };
        let made = match &insn.operand {
            Operand::Var(slot) if is_load(flow, index) => self.local(frame, flow, index, u32::from(*slot)),
            Operand::Var(_) => self.top(frame, flow, index),
            Operand::Iinc { var, by } => {
                let old = self.local(frame, flow, index, u32::from(*var));
                Value::math(Step::Add, old, Value::Int(i64::from(*by)), frame)
            }
            Operand::Ldc(value) => constant(value),
            Operand::Int(number) if insn.opcode != NEWARRAY => Value::Int(i64::from(*number)),
            Operand::Int(_) | Operand::MultiNewArray { .. } => self.make(None),
            Operand::Type(class) => return self.typed(at, flow, insn.opcode, class),
            Operand::Field(member) => {
                let operands = self.operands(at, flow);
                match insn.opcode {
                    GETSTATIC => Value::Constant(Arc::from(format!("{}.{}", member.owner, member.name))),
                    GETFIELD => self.read_field(operands.first()?, &member.name, at),
                    PUTFIELD => {
                        let [object, value] = &operands[..] else { return None };
                        self.write_field(object, &member.owner, &member.name, value, at);
                        return None;
                    }
                    _ => return None,
                }
            }
            Operand::Method(member) => {
                let arguments = self.operands(at, flow);
                self.call(at, member, &arguments, insn.opcode)
            }
            Operand::Dynamic(_) => self.dynamic(at, flow),
            _ => return self.plain(at, flow, insn.opcode),
        };
        Some(made)
    }

    fn operands(&self, at: Site, flow: &MethodFlow) -> Vec<Value> {
        let sources = flow.operands(at.index);
        let mut values: Vec<Value> = sources.iter().map(|sources| self.value(at.frame, sources)).collect();
        if let (true, Some([copy])) = (flow.is(at.index, PUTFIELD), sources.first()) {
            let copy = *copy as usize;
            if [DUP_X1, DUP2_X1].iter().any(|opcode| flow.is(copy, *opcode)) {
                let below = flow.below_top(copy).map(|sources| self.value(at.frame, sources));
                values[0] = below.unwrap_or(Value::Unknown);
            }
        }
        values
    }

    fn typed(&mut self, at: Site, flow: &MethodFlow, opcode: u8, class: &str) -> Option<Value> {
        Some(match opcode {
            NEW => self.make(Some(class)),
            ANEWARRAY => self.make(None),
            CHECKCAST => {
                let value = self.top(at.frame, flow, at.index);
                self.cast(&value, class);
                value
            }
            _ => Value::Unknown,
        })
    }

    fn plain(&mut self, at: Site, flow: &MethodFlow, opcode: u8) -> Option<Value> {
        let math = |walk: &Self, step: Step| {
            let operands = walk.operands(at, flow);
            let [left, right] = &operands[..] else {
                return Value::Unknown;
            };
            Value::math(step, left.clone(), right.clone(), at.frame)
        };
        Some(match opcode {
            ACONST_NULL => Value::Nothing,
            ICONST_M1..=ICONST_5 => Value::Int(i64::from(opcode) - i64::from(ICONST_0)),
            LCONST_0 | LCONST_1 => Value::Int(i64::from(opcode - LCONST_0)),
            FCONST_0..=DCONST_1 => Value::Constant(Arc::from(format!("number {opcode}"))),
            DUP..=DUP2_X2 | I2L..=I2S => self.top(at.frame, flow, at.index),
            IADD..=DADD => math(self, Step::Add),
            ISUB..=DSUB => math(self, Step::Subtract),
            IMUL..=DDIV => math(self, Step::Scale),
            INEG..=DNEG => {
                let value = self.top(at.frame, flow, at.index);
                Value::math(Step::Scale, value, Value::Int(-1), at.frame)
            }
            IALOAD..=SALOAD => {
                let operands = self.operands(at, flow);
                self.element(operands.first()?, operands.get(1)?)
            }
            IASTORE..=SASTORE => {
                let operands = self.operands(at, flow);
                self.put_in(operands.first()?, operands.get(2)?);
                return None;
            }
            MONITORENTER => {
                self.locked = true;
                return None;
            }
            IRETURN..=ARETURN => {
                let value = self.top(at.frame, flow, at.index);
                self.frames[at.frame].returned.push(value);
                return None;
            }
            _ => Value::Unknown,
        })
    }

    fn dynamic(&mut self, at: Site, flow: &MethodFlow) -> Value {
        let captured = self.operands(at, flow);
        let uses = self.program().lambdas(flow);
        let Some(made) = uses.iter().find(|made| made.index == at.index) else {
            return Value::Unknown;
        };
        match (&made.reference, &made.bodies[..]) {
            (Some(member), _) => self.add_function(Function::Reference {
                member: member.clone(),
                captured,
            }),
            (None, [body]) => self.add_function(Function::Body {
                flow: body.clone(),
                captured,
            }),
            _ => Value::Unknown,
        }
    }
}
