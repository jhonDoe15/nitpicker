//! Where ASM makes labels in a method's code, besides the exception table: see `bytecode`.
use super::Reader;
use std::collections::BTreeSet;

const NEW: u8 = 0xbb;
const UNINITIALIZED: u8 = 8;
const OBJECT: u8 = 7;

fn word(code: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_be_bytes(code.get(at..at + 4)?.try_into().ok()?))
}

fn short(code: &[u8], at: usize) -> Option<i16> {
    Some(i16::from_be_bytes(code.get(at..at + 2)?.try_into().ok()?))
}

/// How many bytes the instruction at `pc` takes.
pub fn width(code: &[u8], pc: usize) -> Option<usize> {
    let opcode = *code.get(pc)?;
    Some(match opcode {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11 | 0x13 | 0x14 | 0x84 | 0x99..=0xa8 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => 3,
        0xc5 => 4,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xc4 => {
            if *code.get(pc + 1)? == 0x84 {
                6
            } else {
                4
            }
        }
        0xaa => {
            let base = (pc + 4) & !3;
            let (low, high) = (word(code, base + 4)?, word(code, base + 8)?);
            base + 12 + usize::try_from(i64::from(high) - i64::from(low) + 1).ok()? * 4 - pc
        }
        0xab => base_of(pc) + 8 + usize::try_from(word(code, base_of(pc) + 4)?).ok()? * 8 - pc,
        _ => 1,
    })
}

fn base_of(pc: usize) -> usize {
    (pc + 4) & !3
}

fn target(pc: usize, offset: i64) -> Option<usize> {
    usize::try_from(i64::try_from(pc).ok()? + offset).ok()
}

/// The branch and switch targets of the code.
pub fn branch_targets(code: &[u8]) -> Option<BTreeSet<usize>> {
    let mut labels = BTreeSet::new();
    let mut pc = 0;
    while pc < code.len() {
        match code[pc] {
            0x99..=0xa8 | 0xc6 | 0xc7 => {
                labels.insert(target(pc, i64::from(short(code, pc + 1)?))?);
            }
            0xc8 | 0xc9 => {
                labels.insert(target(pc, i64::from(word(code, pc + 1)?))?);
            }
            0xaa => {
                let base = base_of(pc);
                let (low, high) = (word(code, base + 4)?, word(code, base + 8)?);
                labels.insert(target(pc, i64::from(word(code, base)?))?);
                for index in 0..usize::try_from(i64::from(high) - i64::from(low) + 1).ok()? {
                    labels.insert(target(pc, i64::from(word(code, base + 12 + index * 4)?))?);
                }
            }
            0xab => {
                let base = base_of(pc);
                labels.insert(target(pc, i64::from(word(code, base)?))?);
                for index in 0..usize::try_from(word(code, base + 4)?).ok()? {
                    labels.insert(target(pc, i64::from(word(code, base + 12 + index * 8)?))?);
                }
            }
            _ => {}
        }
        pc += width(code, pc)?;
    }
    Some(labels)
}

/// Reads one attribute of a `Code` attribute: line numbers go to `lines` in table order, labels to `labels`.
pub fn debug_labels(
    attribute: &str,
    body: &mut Reader,
    code: &[u8],
    labels: &mut BTreeSet<usize>,
    lines: &mut Vec<(usize, usize)>,
) -> Option<()> {
    match attribute {
        "LineNumberTable" => {
            for _ in 0..body.u2()? {
                let (pc, line) = (usize::from(body.u2()?), usize::from(body.u2()?));
                labels.insert(pc);
                lines.push((pc, line));
            }
        }
        "LocalVariableTable" | "LocalVariableTypeTable" => {
            for _ in 0..body.u2()? {
                let (start, length) = (usize::from(body.u2()?), usize::from(body.u2()?));
                body.take(6)?;
                labels.extend([start, start + length]);
            }
        }
        "StackMapTable" => frames(body, code, labels)?,
        "RuntimeVisibleTypeAnnotations" | "RuntimeInvisibleTypeAnnotations" => {
            for _ in 0..body.u2()? {
                type_annotation(body, labels)?;
            }
        }
        _ => {}
    }
    Some(())
}

fn frames(body: &mut Reader, code: &[u8], labels: &mut BTreeSet<usize>) -> Option<()> {
    let data = body.data;
    for at in 2..data.len().saturating_sub(2) {
        if data[at] == UNINITIALIZED {
            let offset = usize::from(u16::from_be_bytes([data[at + 1], data[at + 2]]));
            if code.get(offset) == Some(&NEW) {
                labels.insert(offset);
            }
        }
    }
    let mut offset: i64 = -1;
    for _ in 0..body.u2()? {
        let kind = body.u1()?;
        let delta = match kind {
            0..=63 => i64::from(kind),
            64..=127 => {
                verification(body)?;
                i64::from(kind - 64)
            }
            247 => {
                let delta = body.u2()?;
                verification(body)?;
                i64::from(delta)
            }
            248..=251 => i64::from(body.u2()?),
            252..=254 => {
                let delta = body.u2()?;
                for _ in 251..kind {
                    verification(body)?;
                }
                i64::from(delta)
            }
            255 => {
                let delta = body.u2()?;
                for _ in 0..2 {
                    for _ in 0..body.u2()? {
                        verification(body)?;
                    }
                }
                i64::from(delta)
            }
            _ => return None,
        };
        offset += delta + 1;
        labels.insert(usize::try_from(offset).ok()?);
    }
    Some(())
}

fn verification(body: &mut Reader) -> Option<()> {
    if matches!(body.u1()?, OBJECT | UNINITIALIZED) {
        body.u2()?;
    }
    Some(())
}

fn type_annotation(body: &mut Reader, labels: &mut BTreeSet<usize>) -> Option<()> {
    match body.u1()? {
        0x40 | 0x41 => {
            for _ in 0..body.u2()? {
                let (start, length) = (usize::from(body.u2()?), usize::from(body.u2()?));
                body.u2()?;
                labels.extend([start, start + length]);
            }
        }
        0x00 | 0x01 | 0x16 => {
            body.u1()?;
        }
        0x10 | 0x17 | 0x42..=0x46 => {
            body.u2()?;
        }
        0x11 | 0x12 => {
            body.take(2)?;
        }
        0x47..=0x4b => {
            body.take(3)?;
        }
        0x13..=0x15 => {}
        _ => return None,
    }
    let path = usize::from(body.u1()?);
    body.take(path * 2)?;
    annotation(body)
}

fn annotation(body: &mut Reader) -> Option<()> {
    body.u2()?;
    for _ in 0..body.u2()? {
        body.u2()?;
        element(body)?;
    }
    Some(())
}

fn element(body: &mut Reader) -> Option<()> {
    match body.u1()? {
        b'e' => {
            body.take(4)?;
        }
        b'@' => annotation(body)?,
        b'[' => {
            for _ in 0..body.u2()? {
                element(body)?;
            }
        }
        _ => {
            body.u2()?;
        }
    }
    Some(())
}
