//! The code of a class file's methods as ASM's `ClassReader` visits it (ArchUnit reads classes through ASM with no
//! parsing options): the exception table first, then per offset the label ASM made there, the label's line numbers
//! and the instruction. ASM makes labels at branch and switch targets, exception ranges and handlers, line number
//! and local variable entries, local variable type annotations, stack map frames and the `new` an uninitialized
//! frame entry seems to name (a byte scan, as ASM does it), and at the end of the code when something ends there.
mod labels;
pub mod tries;

use crate::java::types::annotation_values::modified_utf8;
use std::collections::BTreeSet;

pub struct Method {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub events: Vec<Event>,
}

pub enum Event {
    TryCatch { start: usize, end: usize, handler: usize, caught: Option<String> },
    Label(usize),
    Line(usize, usize),
    Invoke { opcode: u8, owner: String, name: String, descriptor: String },
    /// An `invokedynamic`: its bootstrap method's class and the second bootstrap argument when it is a method handle.
    Dynamic { bootstrap: String, handle: Option<(String, String, String)> },
    InstanceOf(String),
    Op(u8),
}

#[derive(Clone)]
enum Entry {
    Utf8(String),
    Class(u16),
    Pair(u16, u16),
    Handle(u16),
    Other,
}

pub(super) struct Reader<'a> {
    pub data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn u1(&mut self) -> Option<u8> {
        let value = *self.data.get(self.at)?;
        self.at += 1;
        Some(value)
    }

    pub fn u2(&mut self) -> Option<u16> {
        Some(u16::from(self.u1()?) << 8 | u16::from(self.u1()?))
    }

    pub fn u4(&mut self) -> Option<u32> {
        Some(u32::from(self.u2()?) << 16 | u32::from(self.u2()?))
    }

    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let bytes = self.data.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }
}

struct Pool(Vec<Entry>);

impl Pool {
    fn get(&self, index: u16) -> Option<&Entry> {
        self.0.get(usize::from(index))
    }

    fn utf8(&self, index: u16) -> Option<&str> {
        match self.get(index)? {
            Entry::Utf8(text) => Some(text),
            _ => None,
        }
    }

    fn class(&self, index: u16) -> Option<String> {
        match self.get(index)? {
            Entry::Class(name) => Some(self.utf8(*name)?.replace('/', ".")),
            _ => None,
        }
    }

    fn member(&self, index: u16) -> Option<(String, String, String)> {
        let Entry::Pair(class, pair) = self.get(index)? else { return None };
        let Entry::Pair(name, descriptor) = self.get(*pair)? else { return None };
        Some((self.class(*class)?, self.utf8(*name)?.to_string(), self.utf8(*descriptor)?.to_string()))
    }
}

fn pool(reader: &mut Reader) -> Option<Pool> {
    let count = usize::from(reader.u2()?);
    let mut entries = vec![Entry::Other; count.max(1)];
    let mut index = 1;
    while index < count {
        let tag = reader.u1()?;
        let entry = match tag {
            1 => {
                let size = usize::from(reader.u2()?);
                Entry::Utf8(modified_utf8(reader.take(size)?)?)
            }
            7 => Entry::Class(reader.u2()?),
            9..=12 | 17 | 18 => Entry::Pair(reader.u2()?, reader.u2()?),
            15 => {
                reader.u1()?;
                Entry::Handle(reader.u2()?)
            }
            8 | 16 | 19 | 20 => {
                reader.u2()?;
                Entry::Other
            }
            3 | 4 => {
                reader.u4()?;
                Entry::Other
            }
            5 | 6 => {
                reader.take(8)?;
                Entry::Other
            }
            _ => return None,
        };
        entries[index] = entry;
        index += if matches!(tag, 5 | 6) { 2 } else { 1 };
    }
    Some(Pool(entries))
}

fn skip_attributes(reader: &mut Reader) -> Option<()> {
    for _ in 0..reader.u2()? {
        reader.u2()?;
        let size = reader.u4()? as usize;
        reader.take(size)?;
    }
    Some(())
}

/// The class file's binary name with dots and its methods, in class-file order.
pub fn read(data: &[u8]) -> Option<(String, Vec<Method>)> {
    let mut reader = Reader { data, at: 8 };
    let pool = pool(&mut reader)?;
    reader.take(2)?;
    let name = pool.class(reader.u2()?)?;
    reader.take(2)?;
    let interfaces = usize::from(reader.u2()?);
    reader.take(interfaces * 2)?;
    for _ in 0..reader.u2()? {
        reader.take(6)?;
        skip_attributes(&mut reader)?;
    }
    let mut raw = Vec::new();
    for _ in 0..reader.u2()? {
        let access = reader.u2()?;
        let name = pool.utf8(reader.u2()?)?.to_string();
        let descriptor = pool.utf8(reader.u2()?)?.to_string();
        let mut code = None;
        for _ in 0..reader.u2()? {
            let attribute = pool.utf8(reader.u2()?)?;
            let size = reader.u4()? as usize;
            let bytes = reader.take(size)?;
            if attribute == "Code" {
                code = Some(bytes);
            }
        }
        raw.push((access, name, descriptor, code));
    }
    let mut bootstraps = Vec::new();
    for _ in 0..reader.u2()? {
        let attribute = pool.utf8(reader.u2()?)?.to_string();
        let size = reader.u4()? as usize;
        let mut body = Reader { data: reader.take(size)?, at: 0 };
        if attribute == "BootstrapMethods" {
            for _ in 0..body.u2()? {
                let handle = body.u2()?;
                let arguments = (0..body.u2()?).map(|_| body.u2()).collect::<Option<Vec<u16>>>()?;
                bootstraps.push((handle, arguments));
            }
        }
    }
    let context = Context { pool: &pool, bootstraps: &bootstraps };
    let methods = raw
        .into_iter()
        .map(|(access, name, descriptor, code)| {
            let events = code.map_or(Some(Vec::new()), |code| context.events(code))?;
            Some(Method { access, name, descriptor, events })
        })
        .collect::<Option<Vec<Method>>>()?;
    Some((name, methods))
}

struct Context<'a> {
    pool: &'a Pool,
    bootstraps: &'a [(u16, Vec<u16>)],
}

impl Context<'_> {
    fn handle(&self, index: u16) -> Option<(String, String, String)> {
        let Entry::Handle(reference) = self.pool.get(index)? else { return None };
        self.pool.member(*reference)
    }

    fn dynamic(&self, index: u16) -> Option<Event> {
        let Entry::Pair(bootstrap, _) = self.pool.get(index)? else { return None };
        let (handle, arguments) = self.bootstraps.get(usize::from(*bootstrap))?;
        let (owner, _, _) = self.handle(*handle)?;
        let target = arguments.get(1).and_then(|argument| self.handle(*argument));
        Some(Event::Dynamic { bootstrap: owner, handle: target.filter(|(_, _, descriptor)| descriptor.starts_with('(')) })
    }

    fn events(&self, code: &[u8]) -> Option<Vec<Event>> {
        let mut reader = Reader { data: code, at: 4 };
        let length = reader.u4()? as usize;
        let bytes = reader.take(length)?;
        let mut labels = labels::branch_targets(bytes)?;
        let mut events = Vec::new();
        for _ in 0..reader.u2()? {
            let (start, end, handler) = (usize::from(reader.u2()?), usize::from(reader.u2()?), usize::from(reader.u2()?));
            let caught = reader.u2()?;
            labels.extend([start, end, handler]);
            let caught = if caught == 0 { None } else { Some(self.pool.class(caught)?) };
            events.push(Event::TryCatch { start, end, handler, caught });
        }
        let mut lines = Vec::new();
        for _ in 0..reader.u2()? {
            let attribute = self.pool.utf8(reader.u2()?)?;
            let size = reader.u4()? as usize;
            let mut body = Reader { data: reader.take(size)?, at: 0 };
            labels::debug_labels(attribute, &mut body, bytes, &mut labels, &mut lines)?;
        }
        self.instructions(bytes, &labels, &lines, &mut events)?;
        Some(events)
    }

    fn instructions(&self, bytes: &[u8], labels: &BTreeSet<usize>, lines: &[(usize, usize)], events: &mut Vec<Event>) -> Option<()> {
        let mut pc = 0;
        while pc <= bytes.len() {
            if labels.contains(&pc) {
                events.push(Event::Label(pc));
                events.extend(visited_lines(lines, pc).into_iter().map(|line| Event::Line(pc, line)));
            }
            let Some(&opcode) = bytes.get(pc) else { break };
            let operand = || Some(u16::from_be_bytes([*bytes.get(pc + 1)?, *bytes.get(pc + 2)?]));
            events.push(match opcode {
                0xb6..=0xb9 => {
                    let (owner, name, descriptor) = self.pool.member(operand()?)?;
                    Event::Invoke { opcode, owner, name, descriptor }
                }
                0xba => self.dynamic(operand()?)?,
                0xc1 => Event::InstanceOf(self.pool.class(operand()?)?),
                _ => Event::Op(opcode),
            });
            pc += labels::width(bytes, pc)?;
        }
        Some(())
    }
}

/// The line numbers ASM visits at a label: none until an entry is not 0, then that one and every entry after it.
fn visited_lines(lines: &[(usize, usize)], pc: usize) -> Vec<usize> {
    let here: Vec<usize> = lines.iter().filter(|(at, _)| *at == pc).map(|(_, line)| *line).collect();
    here.iter().position(|line| *line != 0).map_or_else(Vec::new, |first| here[first..].to_vec())
}
