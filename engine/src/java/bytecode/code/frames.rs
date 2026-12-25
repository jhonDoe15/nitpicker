//! The parts of a `Code` attribute that only add labels: stack map frames, read one frame ahead as ASM reads them,
//! and the local-variable ranges of type annotations.
use super::read::Labels;
use super::{F_APPEND, F_CHOP, F_FULL, F_NEW, F_SAME, F_SAME1};
use crate::java::bytecode::annotations;
use crate::java::bytecode::pool::{Malformed, Pool, Read};

const ITEM_OBJECT: u8 = 7;
const ITEM_UNINITIALIZED: u8 = 8;
const NEW: u8 = 187;

/// The reading position in a `StackMapTable` (or a pre-Java-6 `StackMap`): `ClassReader`'s
/// `stackMapFrameOffset` with the frame fields of its `Context`.
pub(super) struct StackMap {
    at: usize,
    end: usize,
    compressed: bool,
    /// The bytecode offset of the frame read last; -1 before the first.
    pub offset: i64,
    kind: i8,
}

impl StackMap {
    /// The attribute body at `at` with `length` bytes.
    pub fn new(at: usize, length: usize, compressed: bool) -> StackMap {
        StackMap {
            at: at + 2,
            end: at + length,
            compressed,
            offset: -1,
            kind: 0,
        }
    }

    /// The type of the frame node ASM adds for the frame read last (frames are not expanded).
    pub fn kind(&self) -> i8 {
        if self.compressed { self.kind } else { F_NEW }
    }

    pub fn exhausted(&self) -> bool {
        self.at >= self.end
    }

    /// Labels for the offsets of uninitialised types: ASM does not decode the table for them, it takes every byte
    /// 8 followed by the offset of a `new` instruction.
    pub fn uninitialized_labels(&self, pool: &Pool, code: usize, labels: &mut Labels) -> Read<()> {
        for at in self.at..self.end.saturating_sub(2) {
            if pool.u1(at)? == ITEM_UNINITIALIZED {
                let offset = usize::from(pool.u2(at + 1)?);
                if offset < labels.code_length() && pool.u1(code + offset)? == NEW {
                    labels.create(offset as i64)?;
                }
            }
        }
        Ok(())
    }

    fn verification_type(&mut self, pool: &Pool, labels: &mut Labels) -> Read<()> {
        let tag = pool.u1(self.at)?;
        self.at += 1;
        match tag {
            0..=6 => {}
            ITEM_OBJECT => {
                pool.optional_class(self.at)?;
                self.at += 2;
            }
            ITEM_UNINITIALIZED => {
                labels.create(i64::from(pool.u2(self.at)?))?;
                self.at += 2;
            }
            _ => return Err(Malformed("unknown verification type")),
        }
        Ok(())
    }

    /// `ClassReader.readStackMapFrame`: reads the next frame and creates the label of its offset.
    pub fn advance(&mut self, pool: &Pool, labels: &mut Labels) -> Read<()> {
        let mut frame = 255;
        if self.compressed {
            frame = pool.u1(self.at)?;
            self.at += 1;
        } else {
            self.offset = -1;
        }
        let delta = match frame {
            0..=63 => {
                self.kind = F_SAME;
                u16::from(frame)
            }
            64..=127 => {
                self.verification_type(pool, labels)?;
                self.kind = F_SAME1;
                u16::from(frame - 64)
            }
            128..=246 => return Err(Malformed("reserved stack map frame type")),
            _ => {
                let delta = pool.u2(self.at)?;
                self.at += 2;
                self.extended(pool, frame, labels)?;
                delta
            }
        };
        self.offset += i64::from(delta) + 1;
        labels.create(self.offset)
    }

    fn extended(&mut self, pool: &Pool, frame: u8, labels: &mut Labels) -> Read<()> {
        match frame {
            247 => {
                self.verification_type(pool, labels)?;
                self.kind = F_SAME1;
            }
            248..=250 => self.kind = F_CHOP,
            251 => self.kind = F_SAME,
            252..=254 => {
                for _ in 251..frame {
                    self.verification_type(pool, labels)?;
                }
                self.kind = F_APPEND;
            }
            _ => {
                self.kind = F_FULL;
                for _ in 0..2 {
                    let count = pool.u2(self.at)?;
                    self.at += 2;
                    for _ in 0..count {
                        self.verification_type(pool, labels)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// `ClassReader.readTypeAnnotations` on a `Runtime(In)VisibleTypeAnnotations` attribute of a `Code` attribute:
/// labels for the ranges of annotated local variables; a target that cannot be in code is an error.
pub(super) fn type_annotation_labels(pool: &Pool, at: usize, labels: &mut Labels) -> Read<()> {
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let target = pool.u1(at_now)?;
        match target {
            0x40 | 0x41 => {
                let ranges = pool.u2(at_now + 1)?;
                at_now += 3;
                for _ in 0..ranges {
                    let start = i64::from(pool.u2(at_now)?);
                    labels.create(start)?;
                    labels.create(start + i64::from(pool.u2(at_now + 2)?))?;
                    at_now += 6;
                }
            }
            0x47..=0x4b => at_now += 4,
            0x10..=0x12 | 0x17 | 0x42..=0x46 => at_now += 3,
            _ => return Err(Malformed("type annotation target that code cannot have")),
        }
        let path = 2 * usize::from(pool.u1(at_now)?);
        at_now = if target == 0x42 {
            annotations::skip_annotation(pool, at_now + 1 + path)?
        } else {
            annotations::skip_values(pool, at_now + 3 + path, true, 0)?
        };
    }
    Ok(())
}
