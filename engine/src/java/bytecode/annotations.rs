//! Annotations with all their element values, as ASM's `AnnotationNode` holds them.
use super::pool::{Malformed, Pool, Read};
use std::sync::Arc;

/// One element value (JVMS 4.7.16.1), with the Java type ASM gives it.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Byte(i8),
    Boolean(bool),
    Char(u16),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Text(Arc<str>),
    /// A class literal: the type descriptor (`Lp/Name;`, `[I`, `V`).
    Class(Arc<str>),
    /// An enum constant: the enum's descriptor and the constant's name.
    Enum(Arc<str>, Arc<str>),
    Annotation(Box<Annotation>),
    Array(Vec<Element>),
}

/// An annotation: its type descriptor and the elements written on it, in class-file order.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub desc: Arc<str>,
    pub values: Vec<(Arc<str>, Element)>,
}

const MAX_DEPTH: u8 = 64;

/// A `Runtime(In)VisibleAnnotations` attribute body at `at`.
pub(super) fn list(pool: &Pool, at: usize) -> Read<Vec<Annotation>> {
    let mut at_now = at + 2;
    let mut found = Vec::new();
    for _ in 0..pool.u2(at)? {
        let (annotation, end) = annotation(pool, at_now, 0)?;
        found.push(annotation);
        at_now = end;
    }
    Ok(found)
}

/// A `Runtime(In)VisibleParameterAnnotations` attribute body: `(parameter, annotation)` in class-file order.
pub(super) fn parameters(pool: &Pool, at: usize) -> Read<Vec<(usize, Annotation)>> {
    let mut at_now = at + 1;
    let mut found = Vec::new();
    for parameter in 0..usize::from(pool.u1(at)?) {
        let count = pool.u2(at_now)?;
        at_now += 2;
        for _ in 0..count {
            let (annotation, end) = annotation(pool, at_now, 0)?;
            found.push((parameter, annotation));
            at_now = end;
        }
    }
    Ok(found)
}

/// An `annotation` structure: `type_index`, then the named element values.
fn annotation(pool: &Pool, at: usize, depth: u8) -> Read<(Annotation, usize)> {
    let desc = pool.text(at)?;
    let mut at_now = at + 4;
    let mut values = Vec::new();
    for _ in 0..pool.u2(at + 2)? {
        let name = pool.text(at_now)?;
        let (value, end) = element(pool, at_now + 2, depth)?;
        values.push((name, value));
        at_now = end;
    }
    Ok((Annotation { desc, values }, at_now))
}

/// `ClassReader.readElementValue`: the value at `at` and the offset after it.
pub(super) fn element(pool: &Pool, at: usize, depth: u8) -> Read<(Element, usize)> {
    if depth > MAX_DEPTH {
        return Err(Malformed("annotation nested too deep"));
    }
    let tag = pool.u1(at)?;
    let constant = || pool.u2(at + 1);
    let value = match tag {
        b'B' => Element::Byte(pool.int(constant()?)? as i8),
        b'C' => Element::Char(pool.int(constant()?)? as u16),
        b'S' => Element::Short(pool.int(constant()?)? as i16),
        b'Z' => Element::Boolean(pool.int(constant()?)? != 0),
        b'D' | b'F' | b'I' | b'J' => number(pool, constant()?)?,
        b's' => Element::Text(pool.text(at + 1)?),
        b'e' => return Ok((Element::Enum(pool.text(at + 1)?, pool.text(at + 3)?), at + 5)),
        b'c' => Element::Class(pool.text(at + 1)?),
        b'@' => {
            let (nested, end) = annotation(pool, at + 1, depth + 1)?;
            return Ok((Element::Annotation(Box::new(nested)), end));
        }
        b'[' => return array(pool, at + 1, depth + 1),
        _ => return Err(Malformed("unknown element value tag")),
    };
    Ok((value, at + 3))
}

fn number(pool: &Pool, index: u16) -> Read<Element> {
    use super::pool::Const;
    Ok(match pool.constant(index)? {
        Const::Int(value) => Element::Int(value),
        Const::Long(value) => Element::Long(value),
        Const::Float(value) => Element::Float(value),
        Const::Double(value) => Element::Double(value),
        _ => return Err(Malformed("element value is not a number")),
    })
}

/// An array value. ASM reads an array whose first element is a primitive as an array of that primitive: every
/// element's constant is read as an int (or with the first tag for long, float and double) whatever its own tag says.
fn array(pool: &Pool, at: usize, depth: u8) -> Read<(Element, usize)> {
    let count = usize::from(pool.u2(at)?);
    let mut at_now = at + 2;
    let mut values = Vec::new();
    let first = if count == 0 { 0 } else { pool.u1(at_now)? };
    for _ in 0..count {
        let index = pool.u2(at_now + 1);
        let (value, end) = match first {
            b'B' => (Element::Byte(pool.int(index?)? as i8), at_now + 3),
            b'Z' => (Element::Boolean(pool.int(index?)? != 0), at_now + 3),
            b'S' => (Element::Short(pool.int(index?)? as i16), at_now + 3),
            b'C' => (Element::Char(pool.int(index?)? as u16), at_now + 3),
            b'I' => (Element::Int(pool.int(index?)?), at_now + 3),
            b'J' | b'F' | b'D' => (wide(pool, first, index?)?, at_now + 3),
            _ => element(pool, at_now, depth)?,
        };
        values.push(value);
        at_now = end;
    }
    Ok((Element::Array(values), at_now))
}

fn wide(pool: &Pool, tag: u8, index: u16) -> Read<Element> {
    let at = pool.entry(index)?;
    let long = i64::from(pool.i4(at)?) << 32 | i64::from(pool.i4(at + 4)? as u32);
    Ok(match tag {
        b'J' => Element::Long(long),
        b'F' => Element::Float(f32::from_bits(pool.i4(at)? as u32)),
        _ => Element::Double(f64::from_bits(long as u64)),
    })
}

/// `ClassReader.readElementValues` without a visitor: the offset after `num_element_value_pairs` values at `at`.
pub(super) fn skip_values(pool: &Pool, at: usize, named: bool, depth: u8) -> Read<usize> {
    if depth > MAX_DEPTH {
        return Err(Malformed("annotation nested too deep"));
    }
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        at_now += if named { 2 } else { 0 };
        at_now = match pool.u1(at_now)? {
            b'e' => at_now + 5,
            b'@' => skip_values(pool, at_now + 3, true, depth + 1)?,
            b'[' => skip_values(pool, at_now + 1, false, depth + 1)?,
            _ => at_now + 3,
        };
    }
    Ok(at_now)
}

/// An `annotation` structure that is read and dropped; an error is the one ASM would raise while visiting it.
pub(super) fn skip_annotation(pool: &Pool, at: usize) -> Read<usize> {
    annotation(pool, at, 0).map(|(_, end)| end)
}
