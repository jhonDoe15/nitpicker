//! ASM's `Frame`: the locals and the operand stack before an instruction, and the effect of each instruction on them.
use super::{Analysed, Interpreter, Unanalyzable, Value};
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, ALOAD, ANEWARRAY, ARETURN, ARRAYLENGTH, ASTORE, ATHROW, CHECKCAST, DCMPG, DNEG, DREM, DUP, DUP_X1,
    DUP_X2, DUP2, DUP2_X1, DUP2_X2, GETFIELD, GETSTATIC, GOTO, I2L, I2S, IADD, IALOAD, IASTORE, IF_ACMPNE, IF_ICMPEQ,
    IFEQ, IFLE, IFNONNULL, IFNULL, IINC, ILOAD, INEG, INSTANCEOF, INVOKEDYNAMIC, INVOKESTATIC, INVOKEVIRTUAL, IRETURN,
    ISHL, ISTORE, JSR, LCMP, LDC, LOOKUPSWITCH, LXOR, MONITORENTER, MONITOREXIT, MULTIANEWARRAY, NEW, NEWARRAY, NOP,
    POP, POP2, PUTFIELD, PUTSTATIC, RET, RETURN, SALOAD, SASTORE, SWAP, TABLESWITCH,
};
use crate::java::bytecode::code::{Insn, Operand};
use crate::java::bytecode::descriptor;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame<V> {
    /// The locals, then the stack from bottom to top.
    values: Vec<V>,
    locals: u16,
    max_stack: u16,
}

const EMPTY_STACK: Unanalyzable = Unanalyzable("Cannot pop operand off an empty stack.");

impl<V: Value> Frame<V> {
    pub(super) fn new(locals: Vec<V>, max_stack: u16) -> Frame<V> {
        Frame {
            locals: locals.len() as u16,
            values: locals,
            max_stack,
        }
    }

    pub fn locals(&self) -> &[V] {
        &self.values[..usize::from(self.locals)]
    }

    pub fn stack(&self) -> &[V] {
        &self.values[usize::from(self.locals)..]
    }

    fn local(&self, index: usize) -> Analysed<&V> {
        self.locals()
            .get(index)
            .ok_or(Unanalyzable("Trying to get an inexistant local variable"))
    }

    fn set_local(&mut self, index: usize, value: V) -> Analysed<()> {
        let slot = self.values[..usize::from(self.locals)].get_mut(index);
        *slot.ok_or(Unanalyzable("Trying to set an inexistant local variable"))? = value;
        Ok(())
    }

    pub(super) fn clear_stack(&mut self) {
        self.values.truncate(usize::from(self.locals));
    }

    fn pop(&mut self) -> Analysed<V> {
        if self.values.len() == usize::from(self.locals) {
            return Err(EMPTY_STACK);
        }
        self.values.pop().ok_or(EMPTY_STACK)
    }

    pub(super) fn push(&mut self, value: V) -> Analysed<()> {
        if self.stack().len() >= usize::from(self.max_stack) {
            return Err(Unanalyzable("Insufficient maximum stack size."));
        }
        self.values.push(value);
        Ok(())
    }

    /// `Frame.merge`: merges `other` into this frame value by value; whether anything changed.
    pub(super) fn merge<I: Interpreter<Value = V>>(&mut self, other: &Frame<V>, interpreter: &mut I) -> Analysed<bool> {
        if self.values.len() != other.values.len() {
            return Err(Unanalyzable("Incompatible stack heights"));
        }
        let mut changed = false;
        for (mine, theirs) in self.values.iter_mut().zip(&other.values) {
            let merged = interpreter.merge(mine, theirs);
            if merged != *mine {
                *mine = merged;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// `Frame.merge(frame, localsUsed)`: takes the other frame's value in each local the subroutine does not use.
    pub(super) fn keep_unused(&mut self, other: &Frame<V>, used: &[bool]) {
        for (index, mine) in self.values[..usize::from(self.locals)].iter_mut().enumerate() {
            if !used.get(index).copied().unwrap_or(false) && *mine != other.values[index] {
                *mine = other.values[index].clone();
            }
        }
    }

    /// `Frame.execute`: pops the operands of the instruction at node `at` and pushes its result.
    pub(super) fn execute<I>(
        &mut self,
        at: usize,
        insn: &Insn,
        interpreter: &mut I,
        returns: Option<&V>,
    ) -> Analysed<()>
    where
        I: Interpreter<Value = V>,
    {
        let opcode = insn.opcode;
        match opcode {
            NOP | GOTO | RET => {}
            ACONST_NULL..=LDC | GETSTATIC | NEW | JSR => {
                let value = interpreter.new_operation(at, insn)?;
                self.push(value)?;
            }
            ILOAD..=ALOAD => {
                let value = interpreter.copy_operation(at, insn, self.local(variable(insn))?)?;
                self.push(value)?;
            }
            ISTORE..=ASTORE => self.store(at, insn, interpreter)?,
            IASTORE..=SASTORE => {
                let (third, second, first) = (self.pop()?, self.pop()?, self.pop()?);
                interpreter.ternary_operation(at, insn, [&first, &second, &third])?;
            }
            POP..=SWAP => self.shuffle(at, insn, interpreter)?,
            IALOAD..=SALOAD | IADD..=DREM | ISHL..=LXOR | LCMP..=DCMPG => {
                let (second, first) = (self.pop()?, self.pop()?);
                let value = interpreter.binary_operation(at, insn, &first, &second)?;
                self.push(value)?;
            }
            IINC => {
                let index = variable(insn);
                let value = interpreter.unary_operation(at, insn, self.local(index)?)?;
                self.set_local(index, value)?;
            }
            INEG..=DNEG | I2L..=I2S | GETFIELD | NEWARRAY | ANEWARRAY | ARRAYLENGTH | CHECKCAST | INSTANCEOF => {
                let operand = self.pop()?;
                let value = interpreter.unary_operation(at, insn, &operand)?;
                self.push(value)?;
            }
            IFEQ..=IFLE
            | TABLESWITCH
            | LOOKUPSWITCH
            | PUTSTATIC
            | ATHROW
            | MONITORENTER
            | MONITOREXIT
            | IFNULL
            | IFNONNULL => {
                let operand = self.pop()?;
                interpreter.unary_operation(at, insn, &operand)?;
            }
            IF_ICMPEQ..=IF_ACMPNE | PUTFIELD => {
                let (second, first) = (self.pop()?, self.pop()?);
                interpreter.binary_operation(at, insn, &first, &second)?;
            }
            IRETURN..=ARETURN => {
                let value = self.pop()?;
                interpreter.unary_operation(at, insn, &value)?;
                interpreter.return_operation(at, insn, &value, returns)?;
            }
            RETURN if returns.is_some() => return Err(Unanalyzable("Incompatible return type")),
            RETURN => {}
            INVOKEVIRTUAL..=INVOKEDYNAMIC => self.invoke(at, insn, interpreter)?,
            MULTIANEWARRAY => {
                let Operand::MultiNewArray { dimensions, .. } = &insn.operand else {
                    return Err(ILLEGAL);
                };
                let operands = self.pop_many(usize::from(*dimensions))?;
                let value = interpreter.nary_operation(at, insn, &operands)?;
                self.push(value)?;
            }
            _ => return Err(ILLEGAL),
        }
        Ok(())
    }

    /// The top `count` values in stack order.
    fn pop_many(&mut self, count: usize) -> Analysed<Vec<V>> {
        if self.stack().len() < count {
            return Err(EMPTY_STACK);
        }
        Ok(self.values.split_off(self.values.len() - count))
    }

    fn store<I: Interpreter<Value = V>>(&mut self, at: usize, insn: &Insn, interpreter: &mut I) -> Analysed<()> {
        let popped = self.pop()?;
        let value = interpreter.copy_operation(at, insn, &popped)?;
        let index = variable(insn);
        let wide = value.size() == 2;
        self.set_local(index, value)?;
        if wide {
            self.set_local(index + 1, interpreter.new_empty_value(index + 1))?;
        }
        if index > 0 && self.local(index - 1)?.size() == 2 {
            self.set_local(index - 1, interpreter.new_empty_value(index - 1))?;
        }
        Ok(())
    }

    fn invoke<I: Interpreter<Value = V>>(&mut self, at: usize, insn: &Insn, interpreter: &mut I) -> Analysed<()> {
        let desc = match &insn.operand {
            Operand::Method(member) => &member.desc,
            Operand::Dynamic(call) => &call.desc,
            _ => return Err(ILLEGAL),
        };
        let receiver = usize::from(insn.opcode != INVOKESTATIC && insn.opcode != INVOKEDYNAMIC);
        let operands = self.pop_many(descriptor::argument_count(desc) + receiver)?;
        let value = interpreter.nary_operation(at, insn, &operands)?;
        if descriptor::returns(desc) != "V" {
            self.push(value)?;
        }
        Ok(())
    }

    /// Pushes copies of popped values: `order` lists positions in `popped`, bottom of the new stack first.
    fn copies<I>(&mut self, at: usize, insn: &Insn, interpreter: &mut I, popped: &[V], order: &[usize]) -> Analysed<()>
    where
        I: Interpreter<Value = V>,
    {
        for position in order {
            let value = interpreter.copy_operation(at, insn, &popped[*position])?;
            self.push(value)?;
        }
        Ok(())
    }

    /// `pop` to `swap`. `v[0]` is the value popped first (ASM's `value1`), and so on.
    fn shuffle<I: Interpreter<Value = V>>(&mut self, at: usize, insn: &Insn, interpreter: &mut I) -> Analysed<()> {
        let mut v: Vec<V> = Vec::with_capacity(4);
        let take = |frame: &mut Frame<V>, v: &mut Vec<V>| -> Analysed<bool> {
            v.push(frame.pop()?);
            Ok(v[v.len() - 1].size() == 1)
        };
        let order: &[usize] = match insn.opcode {
            POP if take(self, &mut v)? => &[],
            POP2 if !take(self, &mut v)? || take(self, &mut v)? => &[],
            DUP if take(self, &mut v)? => &[0, 0],
            DUP_X1 if take(self, &mut v)? & take(self, &mut v)? => &[0, 1, 0],
            DUP_X2 if take(self, &mut v)? => {
                if !take(self, &mut v)? {
                    &[0, 1, 0]
                } else if take(self, &mut v)? {
                    &[0, 2, 1, 0]
                } else {
                    return Err(Unanalyzable("Illegal use of DUP_X2"));
                }
            }
            DUP2 if !take(self, &mut v)? => &[0, 0],
            DUP2 if take(self, &mut v)? => &[1, 0, 1, 0],
            DUP2_X1 | DUP2_X2 => self.wide_dup(insn.opcode, &mut v)?,
            SWAP if take(self, &mut v)? & take(self, &mut v)? => &[0, 1],
            _ => return Err(Unanalyzable("Illegal use of a stack instruction")),
        };
        self.copies(at, insn, interpreter, &v, order)
    }

    /// `dup2_x1` and `dup2_x2`: which copies to push, by the sizes of the values on the stack.
    fn wide_dup(&mut self, opcode: u8, v: &mut Vec<V>) -> Analysed<&'static [usize]> {
        let mut take = |frame: &mut Frame<V>| -> Analysed<bool> {
            v.push(frame.pop()?);
            Ok(v[v.len() - 1].size() == 1)
        };
        let illegal = Err(Unanalyzable("Illegal use of DUP2_X1 or DUP2_X2"));
        if opcode == DUP2_X1 {
            return match (take(self)?, take(self)?) {
                (true, true) if take(self)? => Ok(&[1, 0, 2, 1, 0]),
                (false, true) => Ok(&[0, 1, 0]),
                _ => illegal,
            };
        }
        if !take(self)? {
            return if !take(self)? {
                Ok(&[0, 1, 0])
            } else if take(self)? {
                Ok(&[0, 2, 1, 0])
            } else {
                illegal
            };
        }
        if !take(self)? {
            return illegal;
        }
        if !take(self)? {
            return Ok(&[1, 0, 2, 1, 0]);
        }
        if take(self)? { Ok(&[1, 0, 3, 2, 1, 0]) } else { illegal }
    }
}

const ILLEGAL: Unanalyzable = Unanalyzable("Illegal opcode");

fn variable(insn: &Insn) -> usize {
    match insn.operand {
        Operand::Var(index) | Operand::Iinc { var: index, .. } => usize::from(index),
        _ => usize::MAX,
    }
}
