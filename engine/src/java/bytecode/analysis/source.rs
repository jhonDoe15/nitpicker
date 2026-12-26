//! ASM's `SourceInterpreter`: every value is the set of instructions that can have produced it.
use super::{Analysed, Interpreter, Value};
use crate::java::bytecode::code::opcodes::{
    D2L, DADD, DALOAD, DCONST_0, DCONST_1, DDIV, DMUL, DNEG, DREM, DSUB, F2D, F2L, GETFIELD, GETSTATIC, I2D, I2L, L2D,
    LADD, LALOAD, LAND, LCONST_0, LCONST_1, LDC, LDIV, LMUL, LNEG, LOR, LREM, LSHL, LSHR, LSUB, LUSHR, LXOR,
};
use crate::java::bytecode::code::{Insn, Operand};
use crate::java::bytecode::descriptor;
use std::sync::Arc;

/// The node indices of the producers: none (a parameter, an empty local, a caught exception), one, or a sorted set.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Producers {
    None,
    One(u32),
    Many(Arc<[u32]>),
}

/// ASM's `SourceValue`: the size in slots and the instructions that produced the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceValue {
    pub size: u8,
    producers: Producers,
}

impl SourceValue {
    fn of(size: u8, at: usize) -> SourceValue {
        SourceValue {
            size,
            producers: Producers::One(at as u32),
        }
    }

    /// The node indices of the instructions that can have produced the value, ascending.
    pub fn producers(&self) -> &[u32] {
        match &self.producers {
            Producers::None => &[],
            Producers::One(index) => std::slice::from_ref(index),
            Producers::Many(indices) => indices,
        }
    }
}

impl Value for SourceValue {
    fn size(&self) -> u8 {
        self.size
    }
}

pub struct SourceInterpreter;

fn sized(size: u8, at: usize) -> Analysed<SourceValue> {
    Ok(SourceValue::of(size, at))
}

fn field_size(insn: &Insn) -> u8 {
    match &insn.operand {
        Operand::Field(field) => descriptor::size(&field.desc),
        _ => 1,
    }
}

impl Interpreter for SourceInterpreter {
    type Value = SourceValue;

    fn new_value(&mut self, kind: Option<&str>) -> SourceValue {
        SourceValue {
            size: kind.map_or(1, descriptor::size),
            producers: Producers::None,
        }
    }

    fn new_operation(&mut self, at: usize, insn: &Insn) -> Analysed<SourceValue> {
        let size = match (insn.opcode, &insn.operand) {
            (LCONST_0 | LCONST_1 | DCONST_0 | DCONST_1, _) => 2,
            (LDC, Operand::Ldc(constant)) => constant.size(),
            (GETSTATIC, _) => field_size(insn),
            _ => 1,
        };
        sized(size, at)
    }

    fn copy_operation(&mut self, at: usize, _insn: &Insn, value: &SourceValue) -> Analysed<SourceValue> {
        sized(value.size, at)
    }

    fn unary_operation(&mut self, at: usize, insn: &Insn, _value: &SourceValue) -> Analysed<SourceValue> {
        let size = match insn.opcode {
            LNEG | DNEG | I2L | I2D | L2D | F2L | F2D | D2L => 2,
            GETFIELD => field_size(insn),
            _ => 1,
        };
        sized(size, at)
    }

    fn binary_operation(
        &mut self,
        at: usize,
        insn: &Insn,
        _first: &SourceValue,
        _second: &SourceValue,
    ) -> Analysed<SourceValue> {
        let wide = matches!(
            insn.opcode,
            LALOAD
                | DALOAD
                | LADD
                | DADD
                | LSUB
                | DSUB
                | LMUL
                | DMUL
                | LDIV
                | DDIV
                | LREM
                | DREM
                | LSHL
                | LSHR
                | LUSHR
                | LAND
                | LOR
                | LXOR
        );
        sized(1 + u8::from(wide), at)
    }

    fn ternary_operation(&mut self, at: usize, _insn: &Insn, _values: [&SourceValue; 3]) -> Analysed<SourceValue> {
        sized(1, at)
    }

    fn nary_operation(&mut self, at: usize, insn: &Insn, _values: &[SourceValue]) -> Analysed<SourceValue> {
        let size = match &insn.operand {
            Operand::Method(member) => descriptor::size(descriptor::returns(&member.desc)),
            Operand::Dynamic(call) => descriptor::size(descriptor::returns(&call.desc)),
            _ => 1,
        };
        sized(size, at)
    }

    /// The union of the producers, with the smaller size. Equal to `first` when `second` adds nothing.
    fn merge(&mut self, first: &SourceValue, second: &SourceValue) -> SourceValue {
        let size = first.size.min(second.size);
        let (mine, theirs) = (first.producers(), second.producers());
        if theirs.iter().all(|index| mine.binary_search(index).is_ok()) {
            return SourceValue {
                size,
                producers: first.producers.clone(),
            };
        }
        if mine.is_empty() {
            return SourceValue {
                size,
                producers: second.producers.clone(),
            };
        }
        let mut union = Vec::with_capacity(mine.len() + theirs.len());
        let (mut left, mut right) = (0, 0);
        while left < mine.len() || right < theirs.len() {
            let take_left = right == theirs.len() || left < mine.len() && mine[left] <= theirs[right];
            let next = if take_left { mine[left] } else { theirs[right] };
            left += usize::from(left < mine.len() && mine[left] == next);
            right += usize::from(right < theirs.len() && theirs[right] == next);
            union.push(next);
        }
        SourceValue {
            size,
            producers: Producers::Many(union.into()),
        }
    }
}
