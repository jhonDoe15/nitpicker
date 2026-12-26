//! The constant pool of a class file, as far as the type model needs it.
use super::{Reader, dotted};
use crate::java::types::annotation_values::modified_utf8;

enum Constant<'a> {
    Utf8(&'a [u8]),
    Class(u16),
    Text(u16),
    Int(i32),
    Wide(i64),
    Other,
}

pub(super) struct Pool<'a>(Vec<Constant<'a>>);

impl<'a> Pool<'a> {
    /// The constant pool, read from just after the version: entry 0 is a placeholder, as in the class file.
    pub(super) fn read(reader: &mut Reader<'a>) -> Option<Pool<'a>> {
        let count = reader.u2()? as usize;
        let mut pool = Vec::with_capacity(count);
        pool.push(Constant::Other);
        while pool.len() < count {
            let tag = reader.u1()?;
            pool.push(entry(reader, tag)?);
            // A long or a double takes two slots.
            if matches!(tag, 5 | 6) {
                pool.push(Constant::Other);
            }
        }
        Some(Pool(pool))
    }

    pub(super) fn utf8(&self, index: u16) -> Option<&'a [u8]> {
        match self.0.get(index as usize)? {
            Constant::Utf8(bytes) => Some(*bytes),
            _ => None,
        }
    }

    /// The name of a class as the pool holds it.
    pub(super) fn internal(&self, index: u16) -> Option<&'a [u8]> {
        match self.0.get(index as usize)? {
            Constant::Class(name) => self.utf8(*name),
            _ => None,
        }
    }

    /// The name of a class with dots.
    pub(super) fn class(&self, index: u16) -> Option<String> {
        std::str::from_utf8(self.internal(index)?).ok().map(dotted)
    }

    pub(super) fn is_true(&self, index: u16) -> bool {
        matches!(self.0.get(index as usize), Some(Constant::Int(value)) if *value != 0)
    }

    /// The value of a string or boolean constant.
    pub(super) fn text(&self, index: u16, is_boolean: bool) -> Option<String> {
        match self.0.get(index as usize)? {
            Constant::Text(text) => modified_utf8(self.utf8(*text)?),
            Constant::Int(value) if is_boolean => Some((*value != 0).to_string()),
            _ => None,
        }
    }

    pub(super) fn number(&self, index: u16) -> Option<i64> {
        match self.0.get(index as usize)? {
            Constant::Int(value) => Some(i64::from(*value)),
            Constant::Wide(value) => Some(*value),
            _ => None,
        }
    }
}

fn entry<'a>(reader: &mut Reader<'a>, tag: u8) -> Option<Constant<'a>> {
    Some(match tag {
        1 => {
            let length = reader.u2()? as usize;
            let bytes = reader.data.get(reader.at..reader.at + length)?;
            reader.skip(length)?;
            Constant::Utf8(bytes)
        }
        3 => Constant::Int(reader.u4()? as i32),
        4 => Constant::Wide(i64::from(reader.u4()?)),
        5 | 6 => {
            let high = u64::from(reader.u4()?);
            Constant::Wide(((high << 32) | u64::from(reader.u4()?)) as i64)
        }
        7 => Constant::Class(reader.u2()?),
        8 => Constant::Text(reader.u2()?),
        9 | 10 | 11 | 12 | 17 | 18 => skipped(reader, 4)?,
        15 => skipped(reader, 3)?,
        16 | 19 | 20 => skipped(reader, 2)?,
        _ => return None,
    })
}

fn skipped<'a>(reader: &mut Reader<'a>, length: usize) -> Option<Constant<'a>> {
    reader.skip(length).map(|()| Constant::Other)
}
