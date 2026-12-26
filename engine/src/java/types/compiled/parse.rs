//! One class file: the class, its fields and its methods.
use super::annotations::Marks;
use super::pool::Pool;
use super::signatures::signature_classes;
use super::{CompiledClass, CompiledField, CompiledMethod};
use crate::java::types::classfile::Reader;
use std::collections::BTreeSet;

const PARAMETER_ANNOTATIONS: [&[u8]; 2] = [
    b"RuntimeInvisibleParameterAnnotations",
    b"RuntimeVisibleParameterAnnotations",
];

/// A class file while it is read, with the classes it names so far.
pub(super) struct Parsing<'a> {
    pub(super) reader: Reader<'a>,
    pub(super) pool: Pool<'a>,
    pub(super) refs: BTreeSet<String>,
}

/// An `invokedynamic`: the place of its method in the class, its line and its `BootstrapMethods` entry.
type Site = (usize, usize, u16);

/// One class file: its binary name, with dots, and its members.
pub fn parse(data: &[u8]) -> Option<(String, CompiledClass)> {
    let mut reader = Reader { data, at: 0 };
    if reader.u4()? != 0xCAFE_BABE {
        return None;
    }
    reader.skip(4)?;
    let pool = Pool::read(&mut reader)?;
    let mut parsing = Parsing {
        reader,
        pool,
        refs: BTreeSet::new(),
    };
    let (name, mut class) = parsing.header()?;
    for _ in 0..parsing.reader.u2()? {
        class.fields.push(parsing.field()?);
    }
    let mut sites: Vec<Site> = Vec::new();
    for at in 0..parsing.reader.u2()? {
        let (method, found) = parsing.method()?;
        sites.extend(found.into_iter().map(|(line, entry)| (usize::from(at), line, entry)));
        class.methods.push(method);
    }
    parsing.class_attributes(&name, &mut class, &sites)?;
    class.references = parsing.refs;
    Some((name, class))
}

impl<'a> Parsing<'a> {
    fn header(&mut self) -> Option<(String, CompiledClass)> {
        let access = self.reader.u2()?;
        let name = self.pool.class(self.reader.u2()?)?;
        let superclass = self.pool.class(self.reader.u2()?);
        let mut interfaces = Vec::new();
        for _ in 0..self.reader.u2()? {
            interfaces.extend(self.pool.class(self.reader.u2()?));
        }
        self.refs.extend(superclass.iter().chain(&interfaces).cloned());
        let class = CompiledClass {
            access,
            superclass,
            interfaces,
            ..CompiledClass::default()
        };
        Some((name, class))
    }

    /// Gives every attribute that follows to `read`, by name.
    pub(super) fn attributes(&mut self, mut read: impl FnMut(&mut Self, &'a [u8]) -> Option<()>) -> Option<()> {
        for _ in 0..self.reader.u2()? {
            let attribute = self.pool.utf8(self.reader.u2()?).unwrap_or_default();
            let size = self.reader.u4()? as usize;
            let end = self.reader.at + size;
            read(self, attribute)?;
            self.reader.at = end;
        }
        Some(())
    }

    /// The access bits, name and descriptor a field or method starts with.
    fn member(&mut self) -> Option<(u16, String, String)> {
        let access = self.reader.u2()?;
        let name = self.pool.text(self.reader.u2()?)?;
        let descriptor = self.pool.text(self.reader.u2()?)?;
        signature_classes(&descriptor, &mut self.refs);
        Some((access, name, descriptor))
    }

    fn field(&mut self) -> Option<CompiledField> {
        let (access, name, descriptor) = self.member()?;
        let (mut constant, mut value, mut marks) = (false, None, Marks::default());
        self.attributes(|parsing, attribute| {
            if attribute == b"ConstantValue" {
                constant = true;
                value = parsing.reader.u2().and_then(|at| parsing.pool.constant(at));
            }
            parsing.mark(attribute, &mut marks)
        })?;
        Some(CompiledField {
            name,
            descriptor,
            access,
            constant,
            value,
            generated: marks.generated,
            annotations: marks.names,
            annotation_values: marks.values,
            type_annotations: marks.types,
            signature: marks.signature,
        })
    }

    /// The method, and the line and `BootstrapMethods` entry of each `invokedynamic` in it.
    fn method(&mut self) -> Option<(CompiledMethod, Vec<(usize, u16)>)> {
        let (access, name, descriptor) = self.member()?;
        let mut method = CompiledMethod {
            name,
            descriptor,
            access,
            ..CompiledMethod::default()
        };
        let (mut sites, mut marks) = (Vec::new(), Marks::default());
        self.attributes(|parsing, attribute| {
            if attribute == b"Code" {
                sites.extend(parsing.code(&mut method)?);
            } else if PARAMETER_ANNOTATIONS.contains(&attribute) {
                method.parameter_attributes.extend(parsing.parameter_annotations());
            } else if attribute == b"Exceptions" {
                for _ in 0..parsing.reader.u2()? {
                    let thrown = parsing.reader.u2()?;
                    parsing.pool.refer(&mut parsing.refs, thrown);
                    method.exceptions.extend(parsing.pool.class(thrown));
                }
            }
            parsing.mark(attribute, &mut marks)
        })?;
        method.generated = marks.generated;
        method.annotations = marks.names;
        method.annotation_values = marks.values;
        method.type_annotations = marks.types;
        method.signature = marks.signature;
        Some((method, sites))
    }

    fn class_attributes(&mut self, name: &str, class: &mut CompiledClass, sites: &[Site]) -> Option<()> {
        let (mut enclosing, mut marks) = (None, Marks::default());
        self.attributes(|parsing, attribute| {
            match attribute {
                b"SourceFile" => class.source_file = parsing.pool.text(parsing.reader.u2()?),
                b"EnclosingMethod" => enclosing = parsing.pool.class(parsing.reader.u2()?),
                b"BootstrapMethods" => parsing.bootstrap_methods(class, sites)?,
                b"InnerClasses" => parsing.inner_classes(name, class)?,
                _ => {}
            }
            parsing.mark(attribute, &mut marks)
        })?;
        class.outer = class.outer.take().or(enclosing);
        class.generated = marks.generated;
        class.annotations = marks.names;
        class.annotation_values = marks.values;
        class.type_annotations = marks.types;
        class.signature = marks.signature;
        class.kotlin_kind = marks.kotlin;
        Some(())
    }

    fn bootstrap_methods(&mut self, class: &mut CompiledClass, sites: &[Site]) -> Option<()> {
        for entry in 0..self.reader.u2()? {
            self.reader.skip(2)?;
            for _ in 0..self.reader.u2()? {
                let argument = self.reader.u2()?;
                self.refer_owner(argument);
                let here = sites.iter().filter(|(_, _, site)| *site == entry);
                here.for_each(|(method, line, _)| {
                    let handled = self.pool.handled(argument, *line);
                    class.methods[*method].handles.extend(handled);
                });
            }
        }
        Some(())
    }

    fn inner_classes(&mut self, name: &str, class: &mut CompiledClass) -> Option<()> {
        for _ in 0..self.reader.u2()? {
            let inner = self.pool.class(self.reader.u2()?);
            let outer = self.pool.class(self.reader.u2()?);
            self.reader.skip(2)?;
            let access = self.reader.u2()?;
            if inner.as_deref() == Some(name) {
                class.nested = Some(access);
                class.outer = outer;
            } else if outer.as_deref() == Some(name) {
                class.members.extend(inner);
            }
        }
        Some(())
    }
}
