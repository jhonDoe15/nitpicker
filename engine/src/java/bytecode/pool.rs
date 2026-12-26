//! The constant pool of a class file, read the way ASM's `ClassReader` reads it: entries are found by offset, strings
//! are decoded without validation, and a reference to entry 0 is "absent".
use super::code::InvokeDynamic;
use std::cell::OnceCell;
use std::sync::Arc;

/// A class file ASM would refuse to read (it throws from `ClassReader`), with a short reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed(pub &'static str);

pub type Read<T> = Result<T, Malformed>;

const TRUNCATED: Malformed = Malformed("truncated class file");

/// A field or method reference of an instruction or a method handle.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Member {
    pub owner: Arc<str>,
    pub name: Arc<str>,
    pub desc: Arc<str>,
    /// The reference is a `CONSTANT_InterfaceMethodref`.
    pub interface: bool,
}

/// ASM's `Handle`: `tag` is the reference kind (`H_GETFIELD` = 1 to `H_INVOKEINTERFACE` = 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handle {
    pub tag: u8,
    pub member: Arc<Member>,
}

/// ASM's `ConstantDynamic`.
#[derive(Debug, PartialEq)]
pub struct Dynamic {
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub bootstrap: Handle,
    pub arguments: Vec<Const>,
}

/// A loadable constant, as `ClassReader.readConst` returns it.
#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    Int(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Text(Arc<str>),
    /// ASM's `Type.getObjectType`: an internal name, or a descriptor for an array class.
    Class(Arc<str>),
    /// ASM's `Type.getMethodType`: a method descriptor.
    MethodType(Arc<str>),
    Handle(Handle),
    Dynamic(Arc<Dynamic>),
}

impl Const {
    /// The number of stack slots the constant takes.
    pub fn size(&self) -> u8 {
        match self {
            Const::Long(_) | Const::Double(_) => 2,
            Const::Dynamic(dynamic) => 1 + u8::from(matches!(dynamic.desc.as_bytes().first(), Some(b'J' | b'D'))),
            _ => 1,
        }
    }
}

pub(crate) struct Pool<'a> {
    pub data: &'a [u8],
    /// For each entry the offset just after its tag byte; 0 for entry 0 and the second slot of a long or double.
    offsets: Vec<u32>,
    texts: Vec<OnceCell<Arc<str>>>,
    members: Vec<OnceCell<Arc<Member>>>,
    dynamics: Vec<OnceCell<Arc<Dynamic>>>,
    /// The `invokedynamic` call of each `CONSTANT_InvokeDynamic` entry, built once.
    pub calls: Vec<OnceCell<Arc<InvokeDynamic>>>,
    /// The pool has a dynamic constant or call site, so ASM demands a `BootstrapMethods` attribute.
    pub dynamic: bool,
    /// The offset of each entry of the `BootstrapMethods` attribute.
    pub bootstrap: Vec<usize>,
    /// The offset of `access_flags`, just after the pool.
    pub header: usize,
}

/// How deep dynamic constants may use each other as bootstrap arguments; each is built once.
const MAX_NESTING: u8 = 16;
/// ASM reads the major version as a signed short, so 0x8000 and above pass its check.
const MAX_MAJOR: i16 = 70;

impl<'a> Pool<'a> {
    pub fn new(data: &'a [u8]) -> Read<Pool<'a>> {
        let (offsets, texts, members) = (Vec::new(), Vec::new(), Vec::new());
        let (dynamics, calls, bootstrap) = (Vec::new(), Vec::new(), Vec::new());
        let mut pool = Pool {
            data,
            offsets,
            texts,
            members,
            dynamics,
            calls,
            dynamic: false,
            bootstrap,
            header: 0,
        };
        if pool.i2(6)? > MAX_MAJOR {
            return Err(Malformed("unsupported class file version"));
        }
        let count = usize::from(pool.u2(8)?);
        pool.offsets = vec![0; count];
        let mut at = 10;
        let mut index = 1;
        while index < count {
            pool.offsets[index] = u32::try_from(at + 1).map_err(|_| TRUNCATED)?;
            index += 1;
            at += match pool.u1(at)? {
                9 | 10 | 11 | 3 | 4 | 12 => 5,
                17 | 18 => {
                    pool.dynamic = true;
                    5
                }
                5 | 6 => {
                    index += 1;
                    9
                }
                1 => 3 + usize::from(pool.u2(at + 1)?),
                15 => 4,
                7 | 8 | 16 | 19 | 20 => 3,
                _ => return Err(Malformed("unknown constant pool tag")),
            };
        }
        pool.header = at;
        pool.texts = (0..count).map(|_| OnceCell::new()).collect();
        pool.members = (0..count).map(|_| OnceCell::new()).collect();
        pool.dynamics = (0..count).map(|_| OnceCell::new()).collect();
        pool.calls = (0..count).map(|_| OnceCell::new()).collect();
        Ok(pool)
    }

    pub fn u1(&self, at: usize) -> Read<u8> {
        self.data.get(at).copied().ok_or(TRUNCATED)
    }
    pub fn u2(&self, at: usize) -> Read<u16> {
        let bytes = self.data.get(at..at.wrapping_add(2)).ok_or(TRUNCATED)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }
    pub fn i2(&self, at: usize) -> Read<i16> {
        self.u2(at).map(|value| value as i16)
    }
    pub fn i4(&self, at: usize) -> Read<i32> {
        let bytes = self.data.get(at..at.wrapping_add(4)).ok_or(TRUNCATED)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    /// A length field: ASM reads it as a signed int and a negative one sends it out of the file.
    pub fn length(&self, at: usize) -> Read<usize> {
        usize::try_from(self.i4(at)?).map_err(|_| TRUNCATED)
    }
    fn i8(&self, at: usize) -> Read<i64> {
        Ok(i64::from(self.i4(at)?) << 32 | i64::from(self.i4(at + 4)? as u32))
    }

    /// The offset just after the tag of an entry; `ClassReader.cpInfoOffsets`.
    pub fn entry(&self, index: u16) -> Read<usize> {
        self.offsets
            .get(usize::from(index))
            .map(|offset| *offset as usize)
            .ok_or(Malformed("constant pool index out of range"))
    }
    fn tag(&self, index: u16) -> Read<u8> {
        let offset = self.entry(index)?;
        if offset == 0 {
            Err(Malformed("unusable constant pool entry"))
        } else {
            self.u1(offset - 1)
        }
    }

    /// `ClassReader.readUTF8`: the string whose pool index is stored at `at`; index 0 and offset 0 mean none.
    pub fn optional_text(&self, at: usize) -> Read<Option<Arc<str>>> {
        let index = self.u2(at)?;
        if at == 0 || index == 0 {
            return Ok(None);
        }
        let cell = self
            .texts
            .get(usize::from(index))
            .ok_or(Malformed("constant pool index out of range"))?;
        if let Some(text) = cell.get() {
            return Ok(Some(text.clone()));
        }
        let start = self.entry(index)?;
        let text: Arc<str> = Arc::from(decode(self.data, start + 2, usize::from(self.u2(start)?))?);
        Ok(Some(cell.get_or_init(|| text).clone()))
    }
    pub fn text(&self, at: usize) -> Read<Arc<str>> {
        self.optional_text(at)?.ok_or(Malformed("missing name"))
    }
    /// `ClassReader.readClass`: the name of the class, string or type entry whose index is stored at `at`.
    pub fn optional_class(&self, at: usize) -> Read<Option<Arc<str>>> {
        self.optional_text(self.entry(self.u2(at)?)?)
    }
    pub fn class(&self, at: usize) -> Read<Arc<str>> {
        self.optional_class(at)?.ok_or(Malformed("missing class name"))
    }
    pub fn int(&self, index: u16) -> Read<i32> {
        self.i4(self.entry(index)?)
    }

    /// The field or method reference at a pool index.
    pub fn member(&self, index: u16) -> Read<Arc<Member>> {
        let cell = self
            .members
            .get(usize::from(index))
            .ok_or(Malformed("constant pool index out of range"))?;
        if let Some(member) = cell.get() {
            return Ok(member.clone());
        }
        let at = self.entry(index)?;
        let pair = self.entry(self.u2(at + 2)?)?;
        let member = Member {
            owner: self.class(at)?,
            name: self.text(pair)?,
            desc: self.text(pair + 2)?,
            interface: self.tag(index)? == 11,
        };
        Ok(cell.get_or_init(|| Arc::new(member)).clone())
    }

    /// `ClassReader.readConst`.
    pub fn constant(&self, index: u16) -> Read<Const> {
        self.constant_within(index, 0)
    }

    fn constant_within(&self, index: u16, depth: u8) -> Read<Const> {
        let at = self.entry(index)?;
        Ok(match self.tag(index)? {
            3 => Const::Int(self.i4(at)?),
            4 => Const::Float(f32::from_bits(self.i4(at)? as u32)),
            5 => Const::Long(self.i8(at)?),
            6 => Const::Double(f64::from_bits(self.i8(at)? as u64)),
            7 => Const::Class(self.text(at)?),
            8 => Const::Text(self.text(at)?),
            16 => Const::MethodType(self.text(at)?),
            15 => Const::Handle(Handle {
                tag: self.u1(at)?,
                member: self.member(self.u2(at + 1)?)?,
            }),
            17 => {
                let cell = &self.dynamics[usize::from(index)];
                if let Some(dynamic) = cell.get() {
                    return Ok(Const::Dynamic(dynamic.clone()));
                }
                if depth >= MAX_NESTING {
                    return Err(Malformed("dynamic constants nested too deep"));
                }
                let pair = self.entry(self.u2(at + 2)?)?;
                let (bootstrap, arguments) = self.bootstrap_method(self.u2(at)?, depth + 1)?;
                let dynamic = Dynamic {
                    name: self.text(pair)?,
                    desc: self.text(pair + 2)?,
                    bootstrap,
                    arguments,
                };
                Const::Dynamic(cell.get_or_init(|| Arc::new(dynamic)).clone())
            }
            _ => return Err(Malformed("constant of an unknown kind")),
        })
    }

    /// The handle and the arguments of an entry of the `BootstrapMethods` attribute.
    pub fn bootstrap_method(&self, entry: u16, depth: u8) -> Read<(Handle, Vec<Const>)> {
        let at = *self
            .bootstrap
            .get(usize::from(entry))
            .ok_or(Malformed("bootstrap method out of range"))?;
        let Const::Handle(handle) = self.constant_within(self.u2(at)?, depth)? else {
            return Err(Malformed("bootstrap method is not a handle"));
        };
        let count = usize::from(self.u2(at + 2)?);
        let arguments = (0..count)
            .map(|position| self.constant_within(self.u2(at + 4 + 2 * position)?, depth))
            .collect::<Read<_>>()?;
        Ok((handle, arguments))
    }
}

/// `ClassReader.readUtf`: one, two or three bytes per UTF-16 unit, continuation bytes not checked and, like ASM, read
/// even when they lie after the end of the string. An unpaired surrogate becomes U+FFFD, since a Rust string cannot
/// hold it.
pub(super) fn decode(data: &[u8], start: usize, length: usize) -> Read<String> {
    let end = start.checked_add(length).ok_or(TRUNCATED)?;
    let bytes = data.get(start..end).ok_or(TRUNCATED)?;
    if bytes.is_ascii() {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }
    let mut units: Vec<u16> = Vec::with_capacity(length);
    let mut at = start;
    let next = |at: usize| data.get(at).map(|byte| u16::from(byte & 0x3f)).ok_or(TRUNCATED);
    while at < end {
        let first = u16::from(data[at]);
        if first & 0x80 == 0 {
            units.push(first & 0x7f);
            at += 1;
        } else if first & 0xe0 == 0xc0 {
            units.push(((first & 0x1f) << 6) + next(at + 1)?);
            at += 2;
        } else {
            units.push(((first & 0xf) << 12) + (next(at + 1)? << 6) + next(at + 2)?);
            at += 3;
        }
    }
    Ok(String::from_utf16_lossy(&units))
}
