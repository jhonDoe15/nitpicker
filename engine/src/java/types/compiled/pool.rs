//! The constant pool of a class file.
use super::signatures::signature_classes;
use super::{Call, Value};
use crate::java::types::classfile::Reader;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) enum Constant<'a> {
    Utf8(&'a [u8]),
    Class(u16),
    Member(u16, u16),
    Call(u16, u16),
    Pair(u16, u16),
    Int(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Text(u16),
    /// A method handle: its reference kind (JVMS 4.4.8) and the field or method reference it holds.
    Handle(u8, u16),
    /// An `invokedynamic` call site: the entry of `BootstrapMethods` it starts with.
    Dynamic(u16),
    Other,
}

pub(super) struct Pool<'a>(pub(super) Vec<Constant<'a>>);

impl<'a> Pool<'a> {
    pub(super) fn read(reader: &mut Reader<'a>) -> Option<Pool<'a>> {
        let count = reader.u2()? as usize;
        let mut found = Vec::with_capacity(count);
        found.push(Constant::Other);
        while found.len() < count {
            let entry = entry(reader)?;
            found.push(entry);
            // A long or a double takes two slots.
            if matches!(entry, Constant::Long(_) | Constant::Double(_)) {
                found.push(Constant::Other);
            }
        }
        Some(Pool(found))
    }

    pub(super) fn utf8(&self, index: u16) -> Option<&'a [u8]> {
        match self.0.get(index as usize)? {
            Constant::Utf8(bytes) => Some(bytes),
            _ => None,
        }
    }
    pub(super) fn text(&self, index: u16) -> Option<String> {
        std::str::from_utf8(self.utf8(index)?).ok().map(str::to_string)
    }
    pub(super) fn class(&self, index: u16) -> Option<String> {
        match self.0.get(index as usize)? {
            Constant::Class(name) => Some(self.text(*name)?.replace('/', ".")),
            _ => None,
        }
    }
    /// A string constant, or an annotation's string element (which names a `Utf8` entry), decoded.
    pub(super) fn modified(&self, index: u16) -> Option<String> {
        crate::java::types::annotation_values::modified_utf8(self.utf8(index)?)
    }
    /// The value of a loadable constant: the `ConstantValue` of a field.
    pub(super) fn constant(&self, index: u16) -> Option<Value> {
        Some(match *self.0.get(index as usize)? {
            Constant::Int(value) => Value::Int(i64::from(value)),
            Constant::Long(value) => Value::Int(value),
            Constant::Float(value) => Value::Float(f64::from(value)),
            Constant::Double(value) => Value::Float(value),
            Constant::Text(at) => Value::Text(self.modified(at)?),
            _ => return None,
        })
    }
    /// The class a field, method or method handle reference names, as its constant pool index.
    pub(super) fn owner_index(&self, index: u16) -> Option<u16> {
        match *self.0.get(index as usize)? {
            Constant::Member(class, _) | Constant::Call(class, _) => Some(class),
            Constant::Handle(_, target) => self.owner_index(target),
            _ => None,
        }
    }
    /// Adds the class a `Class` constant names to `refs`; an array type is added as `signature_classes` does.
    pub(super) fn refer(&self, refs: &mut BTreeSet<String>, class: u16) {
        let Some(Constant::Class(name)) = self.0.get(class as usize) else {
            return;
        };
        let Some(text) = self.text(*name) else { return };
        if text.starts_with('[') {
            signature_classes(&text, refs);
        } else {
            refs.insert(text.replace('/', "."));
        }
    }
    /// The class and name of a field reference.
    pub(super) fn member(&self, index: u16) -> Option<(String, String)> {
        let Constant::Member(class, pair) = *self.0.get(index as usize)? else {
            return None;
        };
        let Constant::Pair(name, _) = *self.0.get(pair as usize)? else {
            return None;
        };
        Some((self.class(class)?, self.text(name)?))
    }
    /// The method a method handle names.
    pub(super) fn handled(&self, index: u16, line: usize) -> Option<Call> {
        const INVOKE_STATIC: u8 = 6;
        let Constant::Handle(kind, target) = *self.0.get(index as usize)? else {
            return None;
        };
        self.call(target, kind == INVOKE_STATIC)
            .map(|call| Call { line, ..call })
    }
    /// A method reference of a class or an interface.
    pub(super) fn call(&self, index: u16, is_static: bool) -> Option<Call> {
        let Constant::Call(class, pair) = *self.0.get(index as usize)? else {
            return None;
        };
        let Constant::Pair(name, descriptor) = *self.0.get(pair as usize)? else {
            return None;
        };
        Some(Call {
            is_static,
            owner: self.class(class)?,
            name: self.text(name)?,
            descriptor: self.text(descriptor)?,
            line: 0,
        })
    }
}

fn entry<'a>(reader: &mut Reader<'a>) -> Option<Constant<'a>> {
    Some(match reader.u1()? {
        1 => {
            let length = reader.u2()? as usize;
            let bytes = reader.data.get(reader.at..reader.at + length)?;
            reader.skip(length)?;
            Constant::Utf8(bytes)
        }
        3 => Constant::Int(reader.u4()? as i32),
        4 => Constant::Float(f32::from_bits(reader.u4()?)),
        5 => Constant::Long(wide(reader)? as i64),
        6 => Constant::Double(f64::from_bits(wide(reader)?)),
        7 => Constant::Class(reader.u2()?),
        8 => Constant::Text(reader.u2()?),
        9 => Constant::Member(reader.u2()?, reader.u2()?),
        10 | 11 => Constant::Call(reader.u2()?, reader.u2()?),
        12 => Constant::Pair(reader.u2()?, reader.u2()?),
        15 => Constant::Handle(reader.u1()?, reader.u2()?),
        16 | 19 | 20 => skip(reader, 2)?,
        17 => skip(reader, 4)?,
        18 => {
            let entry = reader.u2()?;
            reader.skip(2)?;
            Constant::Dynamic(entry)
        }
        _ => return None,
    })
}

fn skip<'a>(reader: &mut Reader<'a>, length: usize) -> Option<Constant<'a>> {
    reader.skip(length).map(|()| Constant::Other)
}

fn wide(reader: &mut Reader) -> Option<u64> {
    Some(u64::from(reader.u4()?) << 32 | u64::from(reader.u4()?))
}
