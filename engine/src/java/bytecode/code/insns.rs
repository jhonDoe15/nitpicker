//! One instruction of the `code` array, as `ClassReader.readCode` hands it to a `MethodVisitor`. Jump and switch
//! targets are bytecode offsets here; `read` turns them into node indices.
use super::opcodes::{
    ALOAD, ANEWARRAY, ARRAYLENGTH, ASTORE, ATHROW, BIPUSH, CHECKCAST, DCMPG, DCONST_1, GETSTATIC, I2L, IALOAD, IASTORE,
    IFEQ, IFNONNULL, IFNULL, IINC, ILOAD, INSTANCEOF, INVOKEDYNAMIC, INVOKEINTERFACE, INVOKEVIRTUAL, IRETURN, ISTORE,
    JSR, LDC, LOOKUPSWITCH, LXOR, MONITORENTER, MONITOREXIT, MULTIANEWARRAY, NEW, NEWARRAY, NOP, PUTFIELD, RET, RETURN,
    SALOAD, SIPUSH, TABLESWITCH,
};
use super::{Insn, InvokeDynamic, Operand, Switch};
use crate::java::bytecode::pool::{Malformed, Pool, Read};
use std::sync::Arc;

const ILOAD_0: u8 = 26;
const ISTORE_0: u8 = 59;
const LDC_W: u8 = 19;
const LDC2_W: u8 = 20;
const WIDE: u8 = 196;
const GOTO_W: u8 = 200;
const JSR_W: u8 = 201;

/// A jump target: `offset + delta` must be a position of the labels array (`0..=code length`).
fn target(offset: usize, delta: i64, length: usize) -> Read<u32> {
    let target = offset as i64 + delta;
    if target < 0 || target > length as i64 {
        return Err(Malformed("jump outside the code"));
    }
    Ok(target as u32)
}

/// The instruction at bytecode `offset` of the code starting at `start`, and its length in bytes.
pub(super) fn decode(pool: &Pool, start: usize, offset: usize, length: usize) -> Read<(Insn, usize)> {
    let at = start + offset;
    let opcode = pool.u1(at)?;
    let plain = |opcode: u8, operand: Operand, size: usize| Ok((Insn { opcode, operand }, size));
    match opcode {
        NOP..=DCONST_1 | IALOAD..=SALOAD | IASTORE..=LXOR | I2L..=DCMPG | IRETURN..=RETURN => {
            plain(opcode, Operand::None, 1)
        }
        ARRAYLENGTH | ATHROW | MONITORENTER | MONITOREXIT => plain(opcode, Operand::None, 1),
        BIPUSH | NEWARRAY => plain(opcode, Operand::Int(i32::from(pool.u1(at + 1)? as i8)), 2),
        SIPUSH => plain(opcode, Operand::Int(i32::from(pool.i2(at + 1)?)), 3),
        LDC => plain(LDC, Operand::Ldc(pool.constant(u16::from(pool.u1(at + 1)?))?), 2),
        LDC_W | LDC2_W => plain(LDC, Operand::Ldc(pool.constant(pool.u2(at + 1)?)?), 3),
        ILOAD..=ALOAD | ISTORE..=ASTORE | RET => plain(opcode, Operand::Var(u16::from(pool.u1(at + 1)?)), 2),
        ILOAD_0..=45 => plain(
            ILOAD + ((opcode - ILOAD_0) >> 2),
            Operand::Var(u16::from((opcode - ILOAD_0) & 3)),
            1,
        ),
        ISTORE_0..=78 => plain(
            ISTORE + ((opcode - ISTORE_0) >> 2),
            Operand::Var(u16::from((opcode - ISTORE_0) & 3)),
            1,
        ),
        IINC => plain(
            IINC,
            Operand::Iinc {
                var: u16::from(pool.u1(at + 1)?),
                by: i16::from(pool.u1(at + 2)? as i8),
            },
            3,
        ),
        IFEQ..=JSR | IFNULL | IFNONNULL => plain(
            opcode,
            Operand::Jump(target(offset, i64::from(pool.i2(at + 1)?), length)?),
            3,
        ),
        GOTO_W | JSR_W => plain(
            opcode - 33,
            Operand::Jump(target(offset, i64::from(pool.i4(at + 1)?), length)?),
            5,
        ),
        TABLESWITCH | LOOKUPSWITCH => switch(pool, opcode, start, offset, length),
        GETSTATIC..=PUTFIELD => plain(opcode, Operand::Field(pool.member(pool.u2(at + 1)?)?), 3),
        INVOKEVIRTUAL..=INVOKEINTERFACE => {
            let size = if opcode == INVOKEINTERFACE { 5 } else { 3 };
            plain(opcode, Operand::Method(pool.member(pool.u2(at + 1)?)?), size)
        }
        INVOKEDYNAMIC => {
            let index = pool.u2(at + 1)?;
            let entry = pool.entry(index)?;
            let cell = &pool.calls[usize::from(index)];
            if cell.get().is_none() {
                let pair = pool.entry(pool.u2(entry + 2)?)?;
                let (bootstrap, arguments) = pool.bootstrap_method(pool.u2(entry)?, 0)?;
                let call = InvokeDynamic {
                    name: pool.text(pair)?,
                    desc: pool.text(pair + 2)?,
                    bootstrap,
                    arguments,
                };
                let _ = cell.set(Arc::new(call));
            }
            plain(
                opcode,
                Operand::Dynamic(cell.get().cloned().ok_or(Malformed("unusable constant pool entry"))?),
                5,
            )
        }
        NEW | ANEWARRAY | CHECKCAST | INSTANCEOF => plain(opcode, Operand::Type(pool.class(at + 1)?), 3),
        MULTIANEWARRAY => plain(
            opcode,
            Operand::MultiNewArray {
                desc: pool.class(at + 1)?,
                dimensions: pool.u1(at + 3)?,
            },
            4,
        ),
        WIDE => match pool.u1(at + 1)? {
            inner @ (ILOAD..=ALOAD | ISTORE..=ASTORE | RET) => plain(inner, Operand::Var(pool.u2(at + 2)?), 4),
            IINC => plain(
                IINC,
                Operand::Iinc {
                    var: pool.u2(at + 2)?,
                    by: pool.i2(at + 4)?,
                },
                6,
            ),
            _ => Err(Malformed("unknown wide instruction")),
        },
        _ => Err(Malformed("unknown opcode")),
    }
}

fn switch(pool: &Pool, opcode: u8, start: usize, offset: usize, length: usize) -> Read<(Insn, usize)> {
    let mut at = start + offset + 4 - (offset & 3);
    let jump = |at: usize| target(offset, i64::from(pool.i4(at)?), length);
    let default = jump(at)?;
    let mut switch = Switch {
        min: 0,
        max: 0,
        keys: Vec::new(),
        default,
        targets: Vec::new(),
    };
    if opcode == TABLESWITCH {
        (switch.min, switch.max) = (pool.i4(at + 4)?, pool.i4(at + 8)?);
        at += 12;
        let count = i64::from(switch.max) - i64::from(switch.min) + 1;
        if count < 0 {
            return Err(Malformed("tableswitch with a negative size"));
        }
        for _ in 0..count {
            switch.targets.push(jump(at)?);
            at += 4;
        }
    } else {
        let count = pool.i4(at + 4)?;
        at += 8;
        if count < 0 {
            return Err(Malformed("lookupswitch with a negative size"));
        }
        for _ in 0..count {
            switch.keys.push(pool.i4(at)?);
            switch.targets.push(jump(at + 4)?);
            at += 8;
        }
    }
    Ok((
        Insn {
            opcode,
            operand: Operand::Switch(Arc::new(switch)),
        },
        at - start - offset,
    ))
}
