//! The classes one class file refers to, found the way `jdeps -verbose:class` finds them (JDK 21).
use super::signature;
use std::collections::BTreeSet;

pub struct Unreadable;

type Read<T> = Result<T, Unreadable>;

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u1(&self, at: usize) -> Read<u8> {
        self.0.get(at).copied().ok_or(Unreadable)
    }

    fn u2(&self, at: usize) -> Read<usize> {
        Ok((usize::from(self.u1(at)?) << 8) | usize::from(self.u1(at + 1)?))
    }

    fn u4(&self, at: usize) -> Read<usize> {
        Ok((self.u2(at)? << 16) | self.u2(at + 2)?)
    }
}

pub(super) fn modified_utf8(raw: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(raw.len());
    let mut at = 0;
    while at < raw.len() {
        let first = raw[at];
        let (value, size) = match first {
            0x00..=0x7F => (u16::from(first), 1),
            0xC0..=0xDF if at + 1 < raw.len() => ((u16::from(first & 0x1F) << 6) | u16::from(raw[at + 1] & 0x3F), 2),
            0xE0..=0xEF if at + 2 < raw.len() => (
                (u16::from(first & 0x0F) << 12) | (u16::from(raw[at + 1] & 0x3F) << 6) | u16::from(raw[at + 2] & 0x3F),
                3,
            ),
            _ => (0xFFFD, 1),
        };
        units.push(value);
        at += size;
    }
    String::from_utf16_lossy(&units)
}

struct Pool<'a> {
    bytes: Bytes<'a>,
    offsets: Vec<usize>,
    end: usize,
}

impl<'a> Pool<'a> {
    fn read(data: &'a [u8]) -> Read<Pool<'a>> {
        let bytes = Bytes(data);
        if bytes.u4(0)? != 0xCAFE_BABE {
            return Err(Unreadable);
        }
        let count = bytes.u2(8)?;
        let mut offsets = vec![0; count];
        let (mut at, mut index) = (10, 1);
        while index < count {
            offsets[index] = at;
            let size = match bytes.u1(at)? {
                1 => 3 + bytes.u2(at + 1)?,
                3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => 5,
                5 | 6 => 9,
                7 | 8 | 16 | 19 | 20 => 3,
                15 => 4,
                _ => return Err(Unreadable),
            };
            index += if matches!(bytes.u1(at)?, 5 | 6) { 2 } else { 1 };
            at += size;
        }
        Ok(Pool {
            bytes,
            offsets,
            end: at,
        })
    }

    fn text(&self, index: usize) -> Read<String> {
        let at = *self.offsets.get(index).filter(|at| **at != 0).ok_or(Unreadable)?;
        if self.bytes.u1(at)? != 1 {
            return Err(Unreadable);
        }
        let length = self.bytes.u2(at + 1)?;
        let raw = self.bytes.0.get(at + 3..at + 3 + length).ok_or(Unreadable)?;
        Ok(modified_utf8(raw))
    }

    fn class_name(&self, index: usize) -> Read<String> {
        let at = *self.offsets.get(index).filter(|at| **at != 0).ok_or(Unreadable)?;
        if self.bytes.u1(at)? != 7 {
            return Err(Unreadable);
        }
        self.text(self.bytes.u2(at + 1)?)
    }
}

#[derive(Default)]
pub struct Found(BTreeSet<String>);

impl Found {
    pub fn class(&mut self, internal: &str) {
        let element = internal.trim_start_matches('[');
        if element.len() != internal.len() {
            self.descriptor(element);
        } else if !internal.is_empty() {
            self.0.insert(internal.replace('/', "."));
        }
    }

    pub fn descriptor(&mut self, descriptor: &str) {
        let mut rest = descriptor;
        while let Some(start) = rest.find('L') {
            let after = &rest[start + 1..];
            let Some(end) = after.find(';') else { return };
            self.class(&after[..end]);
            rest = &after[end + 1..];
        }
    }

    pub fn into_names(self) -> BTreeSet<String> {
        self.0
    }
}

fn annotation_types(pool: &Pool, found: &mut Found, mut at: usize, parameters: bool) -> Read<usize> {
    let groups = if parameters {
        let count = usize::from(pool.bytes.u1(at)?);
        at += 1;
        count
    } else {
        1
    };
    for _ in 0..groups {
        let count = pool.bytes.u2(at)?;
        at += 2;
        for _ in 0..count {
            found.descriptor(&pool.text(pool.bytes.u2(at)?)?);
            at = skip_annotation(pool, at)?;
        }
    }
    Ok(at)
}

fn skip_annotation(pool: &Pool, at: usize) -> Read<usize> {
    let pairs = pool.bytes.u2(at + 2)?;
    let mut at = at + 4;
    for _ in 0..pairs {
        at = skip_element(pool, at + 2)?;
    }
    Ok(at)
}

fn skip_element(pool: &Pool, at: usize) -> Read<usize> {
    Ok(match pool.bytes.u1(at)? {
        b'e' => at + 5,
        b'@' => skip_annotation(pool, at + 1)?,
        b'[' => {
            let count = pool.bytes.u2(at + 1)?;
            let mut at = at + 3;
            for _ in 0..count {
                at = skip_element(pool, at)?;
            }
            at
        }
        _ => at + 3,
    })
}

fn attributes(pool: &Pool, found: &mut Found, mut at: usize, bounds: bool) -> Read<usize> {
    let count = pool.bytes.u2(at)?;
    at += 2;
    for _ in 0..count {
        let name = pool.text(pool.bytes.u2(at)?)?;
        let length = pool.bytes.u4(at + 2)?;
        let body = at + 6;
        match name.as_str() {
            "Signature" => signature::names(found, &pool.text(pool.bytes.u2(body)?)?, bounds),
            "Exceptions" => {
                for entry in 0..pool.bytes.u2(body)? {
                    found.class(&pool.class_name(pool.bytes.u2(body + 2 + 2 * entry)?)?);
                }
            }
            "RuntimeVisibleAnnotations" => {
                annotation_types(pool, found, body, false)?;
            }
            "RuntimeVisibleParameterAnnotations" => {
                annotation_types(pool, found, body, true)?;
            }
            _ => {}
        }
        at = body + length;
    }
    Ok(at)
}

fn members(pool: &Pool, found: &mut Found, mut at: usize, bounds: bool) -> Read<usize> {
    let count = pool.bytes.u2(at)?;
    at += 2;
    for _ in 0..count {
        found.descriptor(&pool.text(pool.bytes.u2(at + 4)?)?);
        at = attributes(pool, found, at + 6, bounds)?;
    }
    Ok(at)
}

pub fn edges_of(data: &[u8]) -> Read<(String, BTreeSet<String>)> {
    let pool = Pool::read(data)?;
    let mut found = Found::default();
    let this = pool.class_name(pool.bytes.u2(pool.end + 2)?)?.replace('/', ".");
    for index in 1..pool.offsets.len() {
        let at = pool.offsets[index];
        if at == 0 {
            continue;
        }
        match pool.bytes.u1(at)? {
            7 => found.class(&pool.class_name(index)?),
            12 => found.descriptor(&pool.text(pool.bytes.u2(at + 3)?)?),
            _ => {}
        }
    }
    let mut at = pool.end + 8 + 2 * pool.bytes.u2(pool.end + 6)?;
    at = members(&pool, &mut found, at, false)?;
    at = members(&pool, &mut found, at, true)?;
    attributes(&pool, &mut found, at, false)?;
    let mut names = found.into_names();
    names.remove(&this);
    Ok((this, names))
}
