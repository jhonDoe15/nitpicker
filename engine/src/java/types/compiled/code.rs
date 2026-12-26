//! The code of a method in a class file.
use super::parse::Parsing;
use super::pool::Constant;
use super::{Access, Call, CompiledMethod};

struct Code<'a> {
    bytes: &'a [u8],
    /// Its line table: where an instruction starts, and its line.
    lines: Vec<(usize, usize)>,
}

impl Code<'_> {
    /// The two bytes after the opcode.
    fn operand(&self, pc: usize) -> Option<u16> {
        Some(u16::from_be_bytes([*self.bytes.get(pc + 1)?, *self.bytes.get(pc + 2)?]))
    }

    fn line(&self, pc: usize) -> usize {
        let before = self.lines.iter().filter(|(start, _)| *start <= pc);
        before.max_by_key(|(start, _)| *start).map_or(0, |(_, line)| *line)
    }
}

impl<'a> Parsing<'a> {
    /// Reads a `Code` attribute: the field instructions with their lines, the lowest line and the first instruction's.
    /// Returns the line and the `BootstrapMethods` entry of each `invokedynamic`.
    pub(super) fn code(&mut self, method: &mut CompiledMethod) -> Option<Vec<(usize, u16)>> {
        let code = self.code_table()?;
        method.line = code.lines.iter().map(|(_, line)| *line).min();
        method.entry_line = (!code.lines.is_empty()).then(|| code.line(0));
        let mut pc = 0;
        let mut sites = Vec::new();
        while pc < code.bytes.len() {
            self.refer_operand(&code, pc)?;
            self.instruction(&code, pc, method)?;
            sites.extend(self.site(&code, pc));
            pc += width(code.bytes, pc)?;
        }
        Some(sites)
    }

    fn code_table(&mut self) -> Option<Code<'a>> {
        self.reader.skip(4)?;
        let length = self.reader.u4()? as usize;
        let start = self.reader.at;
        self.reader.skip(length)?;
        let bytes = &self.reader.data[start..start + length];
        for _ in 0..self.reader.u2()? {
            self.reader.skip(6)?;
            let caught = self.reader.u2()?;
            self.pool.refer(&mut self.refs, caught);
        }
        let mut lines = Vec::new();
        self.attributes(|parsing, attribute| {
            if attribute == b"LineNumberTable" {
                for _ in 0..parsing.reader.u2()? {
                    lines.push((parsing.reader.u2()? as usize, parsing.reader.u2()? as usize));
                }
            }
            Some(())
        })?;
        Some(Code { bytes, lines })
    }

    /// Notes the class an instruction names.
    fn refer_operand(&mut self, code: &Code, pc: usize) -> Option<()> {
        match code.bytes[pc] {
            0x12 => self.pool.refer(&mut self.refs, u16::from(*code.bytes.get(pc + 1)?)),
            // ArchUnit records `new`, `instanceof` and class constants, not `checkcast` or array creation.
            0x13 | 0xbb | 0xc1 => self.pool.refer(&mut self.refs, code.operand(pc)?),
            0xb2..=0xb9 => self.refer_owner(code.operand(pc)?),
            _ => {}
        }
        Some(())
    }

    /// Notes the class of a field, method or method handle reference.
    pub(super) fn refer_owner(&mut self, reference: u16) {
        if let Some(class) = self.pool.owner_index(reference) {
            self.pool.refer(&mut self.refs, class);
        }
    }

    fn instruction(&self, code: &Code, pc: usize, method: &mut CompiledMethod) -> Option<()> {
        let opcode = code.bytes[pc];
        match opcode {
            0xb2..=0xb5 => {
                let member = self.pool.member(code.operand(pc)?);
                method.accesses.extend(member.map(|(owner, name)| Access {
                    owner,
                    name,
                    store: opcode == 0xb3 || opcode == 0xb5,
                    is_static: opcode <= 0xb3,
                    line: code.line(pc),
                }));
            }
            0xb6..=0xb9 => {
                let call = self.pool.call(code.operand(pc)?, opcode == 0xb8);
                method.calls.extend(call.map(|call| Call {
                    line: code.line(pc),
                    ..call
                }));
            }
            0x2a => method.loads_this = true,
            0x19 if code.bytes.get(pc + 1) == Some(&0) => method.loads_this = true,
            0xba | 0xbf | 0xc2 => method.opaque = true,
            _ => {}
        }
        Some(())
    }

    /// The line and the `BootstrapMethods` entry of an `invokedynamic`.
    fn site(&self, code: &Code, pc: usize) -> Option<(usize, u16)> {
        let index = code.operand(pc).filter(|_| code.bytes[pc] == 0xba)?;
        match self.pool.0.get(index as usize) {
            Some(Constant::Dynamic(entry)) => Some((code.line(pc), *entry)),
            _ => None,
        }
    }
}

/// How many bytes the instruction at `pc` takes.
pub(in crate::java::types) fn width(code: &[u8], pc: usize) -> Option<usize> {
    let opcode = *code.get(pc)?;
    let word = |at: usize| {
        code.get(at..at + 4)
            .map(|bytes| i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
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
            let (low, high) = (word(base + 4)?, word(base + 8)?);
            base + 12 + usize::try_from(i64::from(high) - i64::from(low) + 1).ok()? * 4 - pc
        }
        0xab => {
            let base = (pc + 4) & !3;
            base + 8 + usize::try_from(word(base + 4)?).ok()? * 8 - pc
        }
        _ => 1,
    })
}
