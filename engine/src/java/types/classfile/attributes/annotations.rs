//! The annotations of a class file, read element by element.
use crate::java::types::annotation_values::{Element, Kept, modified_utf8};
use crate::java::types::classfile::Input;
use crate::java::types::model::{flag, target};
use crate::java::types::typemarks::Mark;

impl<'a> Input<'a> {
    /// Reads the elements of the annotation at `begin` again. `read` gets the name of each and says whether it read the
    /// value.
    pub(super) fn elements(
        &mut self,
        begin: usize,
        mut read: impl FnMut(&mut Self, Option<&'a [u8]>) -> Option<bool>,
    ) -> Option<()> {
        self.reader.at = begin + 2;
        for _ in 0..self.reader.u2()? {
            let name = self.pool.utf8(self.reader.u2()?);
            if !read(self, name)? {
                self.skip_element()?;
            }
        }
        Some(())
    }

    /// The constant an element holds, when its value has that tag.
    pub(super) fn constant_tagged(&mut self, tag: u8) -> Option<Option<u16>> {
        if self.reader.data.get(self.reader.at) != Some(&tag) {
            return Some(None);
        }
        self.reader.skip(1)?;
        self.reader.u2().map(Some)
    }

    fn skip_element(&mut self) -> Option<()> {
        match self.reader.u1()? {
            b'e' => self.reader.skip(4),
            b'@' => self.skip_annotation().map(|_| ()),
            b'[' => {
                for _ in 0..self.reader.u2()? {
                    self.skip_element()?;
                }
                Some(())
            }
            _ => self.reader.skip(2),
        }
    }

    /// Reads one element value whole.
    fn element_value(&mut self) -> Option<Element> {
        Some(match self.reader.u1()? {
            b's' => self
                .pool
                .utf8(self.reader.u2()?)
                .and_then(modified_utf8)
                .map_or(Element::Other, Element::Text),
            b'c' => self
                .pool
                .utf8(self.reader.u2()?)
                .and_then(annotation_name)
                .map_or(Element::Other, Element::Class),
            b'e' => {
                self.reader.skip(4)?;
                Element::Enum
            }
            b'[' => {
                let mut values = Vec::new();
                for _ in 0..self.reader.u2()? {
                    values.push(self.element_value()?);
                }
                Element::Array(values)
            }
            b'@' => {
                self.skip_annotation()?;
                Element::Annotation
            }
            _ => {
                self.reader.skip(2)?;
                Element::Other
            }
        })
    }

    /// Reads one annotation with its element values.
    pub(super) fn kept_annotation(&mut self) -> Option<Kept> {
        let name = self.pool.utf8(self.reader.u2()?).and_then(annotation_name);
        let mut elements = Vec::new();
        for _ in 0..self.reader.u2()? {
            let key = self.pool.utf8(self.reader.u2()?).and_then(modified_utf8);
            let value = self.element_value()?;
            elements.extend(key.map(|key| (key, value)));
        }
        name.map(|name| Kept { name, elements })
    }

    /// Reads one element value and adds the constant names of the enum values in it.
    pub(super) fn enum_names(&mut self, out: &mut Vec<&'a [u8]>) -> Option<()> {
        match self.reader.u1()? {
            b'e' => {
                self.reader.skip(2)?;
                out.extend(self.pool.utf8(self.reader.u2()?));
                Some(())
            }
            b'[' => {
                for _ in 0..self.reader.u2()? {
                    self.enum_names(out)?;
                }
                Some(())
            }
            b'@' => self.skip_annotation().map(|_| ()),
            _ => self.reader.skip(2),
        }
    }

    /// Reads one annotation: its type descriptor, and for `@Target` the element types it lists.
    pub(super) fn annotation(&mut self, targets: &mut Option<u16>, retention: &mut u32) -> Option<&'a [u8]> {
        let kind = self.pool.utf8(self.reader.u2()?)?;
        let target = kind == b"Ljava/lang/annotation/Target;";
        let retained = kind == b"Ljava/lang/annotation/Retention;";
        for _ in 0..self.reader.u2()? {
            self.reader.skip(2)?;
            if retained {
                let mut names = Vec::new();
                self.enum_names(&mut names)?;
                *retention |= names
                    .iter()
                    .filter_map(|name| std::str::from_utf8(name).ok())
                    .fold(0, |bits, name| bits | flag::of_retention(name));
            } else if target {
                let mut names = Vec::new();
                self.enum_names(&mut names)?;
                let bits = names
                    .iter()
                    .filter_map(|name| std::str::from_utf8(name).ok())
                    .fold(0, |bits, name| bits | target::bit(name));
                *targets = Some(targets.unwrap_or(0) | bits);
            } else {
                self.skip_element()?;
            }
        }
        if target && targets.is_none() {
            *targets = Some(0);
        }
        Some(kind)
    }

    /// Skips one annotation and gives the index of its type descriptor.
    pub(super) fn skip_annotation(&mut self) -> Option<u16> {
        let kind = self.reader.u2()?;
        for _ in 0..self.reader.u2()? {
            self.reader.skip(2)?;
            self.skip_element()?;
        }
        Some(kind)
    }

    /// Reads one annotation: the index of its type descriptor and, when its first element is a string, that string's
    /// index.
    pub(super) fn read_annotation(&mut self) -> Option<(u16, Option<u16>)> {
        let kind = self.reader.u2()?;
        let mut text = None;
        for position in 0..self.reader.u2()? {
            self.reader.skip(2)?;
            let before = self.reader.at;
            if self.reader.u1()? == b's' && position == 0 {
                text = Some(self.reader.u2()?);
            } else {
                self.reader.at = before;
                self.skip_element()?;
            }
        }
        Some((kind, text))
    }

    /// The constant pool entries of the strings an element holds, alone or in an array.
    pub(super) fn element_strings(&mut self, into: &mut Vec<u16>) -> Option<()> {
        let start = self.reader.at;
        match self.reader.u1()? {
            b's' => into.push(self.reader.u2()?),
            b'[' => {
                for _ in 0..self.reader.u2()? {
                    self.element_strings(into)?;
                }
            }
            _ => {
                self.reader.at = start;
                self.skip_element()?;
            }
        }
        Some(())
    }

    /// One entry of a type annotations attribute. Gives nothing for a target that only code attributes hold.
    pub(super) fn type_annotation(&mut self) -> Option<Mark> {
        let target = self.reader.u1()?;
        let index = match target {
            0x00 | 0x01 | 0x16 => self.reader.u1()?,
            0x10 | 0x17 => self.reader.skip(2).map(|()| 0)?,
            0x11 | 0x12 => self.reader.skip(2).map(|()| 0)?,
            0x13..=0x15 => 0,
            _ => return None,
        };
        let steps = self.reader.u1()?;
        let path = (0..steps)
            .map(|_| Some((self.reader.u1()?, self.reader.u1()?)))
            .collect::<Option<Vec<_>>>()?;
        let kind = self.skip_annotation()?;
        let name = annotation_name(self.pool.utf8(kind)?)?;
        Some(Mark {
            target,
            index,
            path,
            name,
        })
    }
}

pub(in crate::java::types::classfile) fn annotation_name(descriptor: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(descriptor)
        .ok()?
        .strip_prefix('L')?
        .strip_suffix(';')?;
    Some(text.replace(['/', '$'], "."))
}
