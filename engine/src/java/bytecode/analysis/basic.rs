//! ASM's `BasicInterpreter`: every value is its kind (int, float, long, double, reference), and two different kinds
//! merge into "uninitialised". It is the second interpreter of the analyser, next to `source`.
use super::{Analysed, Interpreter, Unanalyzable, Value};
use crate::java::bytecode::code::opcodes::{
    AALOAD, ACONST_NULL, ANEWARRAY, ARRAYLENGTH, BALOAD, BIPUSH, CALOAD, CHECKCAST, D2F, D2I, D2L, DADD, DALOAD, DCMPG,
    DCMPL, DCONST_0, DCONST_1, DDIV, DMUL, DNEG, DREM, DSUB, F2D, F2I, F2L, FADD, FALOAD, FCMPG, FCMPL, FCONST_0,
    FCONST_2, FDIV, FMUL, FNEG, FREM, FSUB, GETFIELD, GETSTATIC, I2B, I2C, I2D, I2F, I2L, I2S, IADD, IALOAD, IAND,
    ICONST_5, ICONST_M1, IDIV, IINC, IMUL, INEG, INSTANCEOF, IOR, IREM, ISHL, ISHR, ISUB, IUSHR, IXOR, JSR, L2D, L2F,
    L2I, LADD, LALOAD, LAND, LCMP, LCONST_0, LCONST_1, LDC, LDIV, LMUL, LNEG, LOR, LREM, LSHL, LSHR, LSUB, LUSHR, LXOR,
    NEW, NEWARRAY, SALOAD, SIPUSH,
};
use crate::java::bytecode::code::{Insn, Operand};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Const;

/// ASM's `BasicValue` constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasicValue {
    Uninitialized,
    Int,
    Float,
    Long,
    Double,
    Reference,
    /// `RETURNADDRESS_VALUE`: what a `jsr` pushes.
    ReturnAddress,
}

impl Value for BasicValue {
    fn size(&self) -> u8 {
        1 + u8::from(matches!(self, BasicValue::Long | BasicValue::Double))
    }
}

pub struct BasicInterpreter;

fn of(desc: &str) -> BasicValue {
    match desc.as_bytes().first() {
        Some(b'Z' | b'C' | b'B' | b'S' | b'I') => BasicValue::Int,
        Some(b'F') => BasicValue::Float,
        Some(b'J') => BasicValue::Long,
        Some(b'D') => BasicValue::Double,
        Some(b'[' | b'L') => BasicValue::Reference,
        _ => BasicValue::Uninitialized,
    }
}

fn field(insn: &Insn) -> BasicValue {
    match &insn.operand {
        Operand::Field(field) => of(&field.desc),
        _ => BasicValue::Uninitialized,
    }
}

impl Interpreter for BasicInterpreter {
    type Value = BasicValue;

    fn new_value(&mut self, kind: Option<&str>) -> BasicValue {
        kind.map_or(BasicValue::Uninitialized, of)
    }

    fn new_operation(&mut self, _at: usize, insn: &Insn) -> Analysed<BasicValue> {
        Ok(match (insn.opcode, &insn.operand) {
            (ACONST_NULL | NEW, _) => BasicValue::Reference,
            (ICONST_M1..=ICONST_5 | BIPUSH | SIPUSH, _) => BasicValue::Int,
            (LCONST_0 | LCONST_1, _) => BasicValue::Long,
            (FCONST_0..=FCONST_2, _) => BasicValue::Float,
            (DCONST_0 | DCONST_1, _) => BasicValue::Double,
            (LDC, Operand::Ldc(constant)) => match constant {
                Const::Int(_) => BasicValue::Int,
                Const::Float(_) => BasicValue::Float,
                Const::Long(_) => BasicValue::Long,
                Const::Double(_) => BasicValue::Double,
                Const::Dynamic(dynamic) => of(&dynamic.desc),
                _ => BasicValue::Reference,
            },
            (GETSTATIC, _) => field(insn),
            (JSR, _) => BasicValue::ReturnAddress,
            _ => return Err(Unanalyzable("Illegal opcode")),
        })
    }

    fn copy_operation(&mut self, _at: usize, _insn: &Insn, value: &BasicValue) -> Analysed<BasicValue> {
        Ok(*value)
    }

    fn unary_operation(&mut self, _at: usize, insn: &Insn, _value: &BasicValue) -> Analysed<BasicValue> {
        Ok(match insn.opcode {
            INEG | IINC | L2I | F2I | D2I | I2B | I2C | I2S | ARRAYLENGTH | INSTANCEOF => BasicValue::Int,
            FNEG | I2F | L2F | D2F => BasicValue::Float,
            LNEG | I2L | F2L | D2L => BasicValue::Long,
            DNEG | I2D | L2D | F2D => BasicValue::Double,
            GETFIELD => field(insn),
            NEWARRAY if !matches!(insn.operand, Operand::Int(4..=11)) => {
                return Err(Unanalyzable("Invalid array type"));
            }
            NEWARRAY | ANEWARRAY | CHECKCAST => BasicValue::Reference,
            _ => BasicValue::Uninitialized,
        })
    }

    fn binary_operation(
        &mut self,
        _at: usize,
        insn: &Insn,
        _first: &BasicValue,
        _second: &BasicValue,
    ) -> Analysed<BasicValue> {
        Ok(match insn.opcode {
            IALOAD | BALOAD | CALOAD | SALOAD | IADD | ISUB | IMUL | IDIV | IREM | ISHL | ISHR | IUSHR | IAND | IOR
            | IXOR => BasicValue::Int,
            FALOAD | FADD | FSUB | FMUL | FDIV | FREM => BasicValue::Float,
            LALOAD | LADD | LSUB | LMUL | LDIV | LREM | LSHL | LSHR | LUSHR | LAND | LOR | LXOR => BasicValue::Long,
            DALOAD | DADD | DSUB | DMUL | DDIV | DREM => BasicValue::Double,
            AALOAD => BasicValue::Reference,
            LCMP | FCMPL | FCMPG | DCMPL | DCMPG => BasicValue::Int,
            _ => BasicValue::Uninitialized,
        })
    }

    fn ternary_operation(&mut self, _at: usize, _insn: &Insn, _values: [&BasicValue; 3]) -> Analysed<BasicValue> {
        Ok(BasicValue::Uninitialized)
    }

    fn nary_operation(&mut self, _at: usize, insn: &Insn, _values: &[BasicValue]) -> Analysed<BasicValue> {
        Ok(match &insn.operand {
            Operand::Method(member) => of(descriptor::returns(&member.desc)),
            Operand::Dynamic(call) => of(descriptor::returns(&call.desc)),
            _ => BasicValue::Reference,
        })
    }

    fn merge(&mut self, first: &BasicValue, second: &BasicValue) -> BasicValue {
        if first == second {
            *first
        } else {
            BasicValue::Uninitialized
        }
    }
}
