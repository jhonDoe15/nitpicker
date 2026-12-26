//! The annotations of a class file.
use super::parse::Parsing;
use super::signatures::{descriptor_name, signature_classes};
use super::{Annotation, Value};

const MAX_DEPTH: u8 = 64;
const ANNOTATIONS: [&[u8]; 2] = [b"RuntimeInvisibleAnnotations", b"RuntimeVisibleAnnotations"];
const TYPE_ANNOTATIONS: [&[u8]; 2] = [b"RuntimeInvisibleTypeAnnotations", b"RuntimeVisibleTypeAnnotations"];

/// What a class, a field and a method can each carry.
#[derive(Default)]
pub(super) struct Marks {
    pub(super) names: Vec<String>,
    pub(super) values: Vec<Annotation>,
    /// The names of its type annotations.
    pub(super) types: Vec<String>,
    pub(super) signature: Option<String>,
    /// Whether `@lombok.Generated` is one of the annotations.
    pub(super) generated: bool,
    /// The `k` of `@kotlin.Metadata`.
    pub(super) kotlin: Option<i32>,
}

impl Marks {
    fn add(&mut self, read: Annotation) {
        self.generated |= read.name == "lombok.Generated";
        if read.name == "kotlin.Metadata" {
            self.kotlin = kind_of(&read);
        }
        self.names.push(read.name.clone());
        self.values.push(read);
    }
}

impl Parsing<'_> {
    /// Reads the attribute when it holds annotations or a signature.
    pub(super) fn mark(&mut self, attribute: &[u8], marks: &mut Marks) -> Option<()> {
        if ANNOTATIONS.contains(&attribute) {
            for _ in 0..self.reader.u2()? {
                marks.add(self.annotation(0)?);
            }
        } else if TYPE_ANNOTATIONS.contains(&attribute) {
            let _ = self.type_annotations(&mut marks.types);
        } else if attribute == b"Signature" {
            marks.signature = self.pool.text(self.reader.u2()?);
            signature_classes(marks.signature.as_deref().unwrap_or_default(), &mut self.refs);
        }
        Some(())
    }

    /// Reads a type annotations attribute (JVMS 4.7.20): the names of its annotations go to `names`, the classes they
    /// name to `refs`.
    fn type_annotations(&mut self, names: &mut Vec<String>) -> Option<()> {
        for _ in 0..self.reader.u2()? {
            match self.reader.u1()? {
                0x00 | 0x01 | 0x16 => self.reader.skip(1)?,
                0x10 | 0x11 | 0x12 | 0x17 | 0x42..=0x46 => self.reader.skip(2)?,
                0x13..=0x15 => {}
                0x40 | 0x41 => {
                    let entries = self.reader.u2()? as usize;
                    self.reader.skip(entries * 6)?;
                }
                0x47..=0x4b => self.reader.skip(3)?,
                _ => return None,
            }
            let path = self.reader.u1()? as usize;
            self.reader.skip(path * 2)?;
            names.push(self.annotation(0)?.name);
        }
        Some(())
    }

    /// Reads a parameter annotations attribute: the annotations of each parameter it lists. The classes they name go to
    /// `refs`.
    pub(super) fn parameter_annotations(&mut self) -> Option<Vec<Vec<Annotation>>> {
        let mut parameters = Vec::new();
        for _ in 0..self.reader.u1()? {
            parameters.push(
                (0..self.reader.u2()?)
                    .map(|_| self.annotation(0))
                    .collect::<Option<Vec<_>>>()?,
            );
        }
        Some(parameters)
    }

    /// Reads one annotation: its name with dots and its element values. The classes it names go to `refs`.
    fn annotation(&mut self, depth: u8) -> Option<Annotation> {
        let kind = self.pool.text(self.reader.u2()?)?;
        signature_classes(&kind, &mut self.refs);
        let name = kind
            .strip_prefix('L')
            .and_then(|inner| inner.strip_suffix(';'))
            .unwrap_or(&kind)
            .replace('/', ".");
        let mut elements = Vec::new();
        for _ in 0..self.reader.u2()? {
            let key = self.pool.text(self.reader.u2()?)?;
            elements.push((key, self.element(depth)?));
        }
        Some(Annotation { name, elements })
    }

    /// Reads an element value; the classes it names go to `refs`.
    fn element(&mut self, depth: u8) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        let tag = self.reader.u1()?;
        Some(match tag {
            b'B' | b'C' | b'I' | b'S' | b'J' | b'Z' | b'F' | b'D' => {
                let value = self.pool.constant(self.reader.u2()?)?;
                match (tag, value) {
                    (b'Z', Value::Int(value)) => Value::Boolean(value != 0),
                    (_, value) => value,
                }
            }
            b's' => Value::Text(self.pool.modified(self.reader.u2()?)?),
            b'e' => {
                let kind = self.pool.text(self.reader.u2()?)?;
                signature_classes(&kind, &mut self.refs);
                Value::Enum(descriptor_name(&kind), self.pool.text(self.reader.u2()?)?)
            }
            b'c' => {
                let kind = self.pool.text(self.reader.u2()?)?;
                signature_classes(&kind, &mut self.refs);
                Value::Class(descriptor_name(&kind))
            }
            b'@' => Value::Annotation(Box::new(self.annotation(depth + 1)?)),
            b'[' => Value::Array(
                (0..self.reader.u2()?)
                    .map(|_| self.element(depth + 1))
                    .collect::<Option<Vec<_>>>()?,
            ),
            _ => return None,
        })
    }
}

/// The `k` int element of an annotation, as `@kotlin.Metadata` gives it.
fn kind_of(annotation: &Annotation) -> Option<i32> {
    annotation
        .elements
        .iter()
        .find(|(key, _)| key == "k")
        .and_then(|(_, value)| match value {
            Value::Int(value) => i32::try_from(*value).ok(),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java::types::classfile::Reader;
    use crate::java::types::compiled::pool::{Constant, Pool};
    use std::collections::BTreeSet;

    fn nested(levels: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        for _ in 0..levels {
            bytes.extend([0, 1, 0, 1, 0, 2, b'@']);
        }
        bytes.extend([0, 1, 0, 1, 0, 2, b's', 0, 3]);
        bytes
    }

    fn read(levels: usize) -> Option<Annotation> {
        let pool = Pool(vec![
            Constant::Other,
            Constant::Utf8(b"LA;"),
            Constant::Utf8(b"v"),
            Constant::Utf8(b"x"),
        ]);
        let data = nested(levels);
        let mut parsing = Parsing {
            reader: Reader { data: &data, at: 0 },
            pool,
            refs: BTreeSet::new(),
        };
        parsing.annotation(0)
    }

    #[test]
    fn stops_at_annotation_values_nested_too_deep() {
        assert!(read(MAX_DEPTH as usize).is_some());
        assert!(read(MAX_DEPTH as usize + 1).is_none());
        let deep = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| read(1_000_000).is_none());
        assert!(deep.expect("thread").join().expect("no overflow"));
    }
}
