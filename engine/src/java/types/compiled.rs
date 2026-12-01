//! The members of the run's own classes as javac wrote them into the build's class files: access bits, the methods
//! Lombok wrote (`@lombok.Generated`), their first lines and the fields their code loads and stores. Read only for
//! runs over code compiled with Lombok, from the class directories the build gives (`Options::classes`).
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const ACC_PUBLIC: u16 = 0x0001;
pub const ACC_PRIVATE: u16 = 0x0002;
pub const ACC_PROTECTED: u16 = 0x0004;
pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_FINAL: u16 = 0x0010;
pub const ACC_SYNCHRONIZED: u16 = 0x0020;
pub const ACC_NATIVE: u16 = 0x0100;

const GENERATED: &[u8] = b"Llombok/Generated;";

/// A load or store of a field in a method's code.
#[derive(Clone, Debug)]
pub struct Access {
    /// The class the instruction names, a binary name with dots: `p.Outer$Inner`.
    pub owner: String,
    pub name: String,
    pub store: bool,
    pub is_static: bool,
    pub line: usize,
}

/// A call in a method's code: the class the instruction names, the method's name and descriptor.
#[derive(Clone, Debug)]
pub struct Call {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
}

#[derive(Clone, Debug)]
pub struct CompiledMethod {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    /// Lombok wrote it: it carries `@lombok.Generated`.
    pub generated: bool,
    /// The lowest line of its line table.
    pub line: Option<usize>,
    /// The line of its first instruction.
    pub entry_line: Option<usize>,
    pub accesses: Vec<Access>,
    pub calls: Vec<Call>,
    /// Its code loads local 0, which is `this` in an instance method.
    pub loads_this: bool,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CompiledField {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    /// javac wrote a `ConstantValue` for it: a final field set to a compile-time constant.
    pub constant: bool,
    /// Lombok wrote it: it carries `@lombok.Generated`.
    pub generated: bool,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CompiledClass {
    pub access: u16,
    /// Lombok wrote the whole class (a builder): it carries `@lombok.Generated`.
    pub generated: bool,
    /// For a member class: the access bits its `InnerClasses` entry gives, `static` among them.
    pub nested: Option<u16>,
    /// The member classes it declares, by binary name with dots.
    pub members: Vec<String>,
    /// Its superclass and interfaces, by binary name with dots.
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    /// The annotations javac kept on it (class and runtime retention), by name with dots.
    pub annotations: Vec<String>,
    /// The class around it: its `InnerClasses` entry's outer class, else its `EnclosingMethod`'s class
    /// (a local or anonymous class). ArchUnit's `getEnclosingClass`.
    pub outer: Option<String>,
    /// The `SourceFile` attribute.
    pub source_file: Option<String>,
    /// The `k` of `@kotlin.Metadata`: 1 class, 2 file facade, 3 synthetic class, 4 multi-file facade, 5 part.
    pub kotlin_kind: Option<i32>,
    /// The classes it depends on as ArchUnit's `getDirectDependenciesFromSelf` lists them, by binary name with dots:
    /// its supertypes, the types in its member descriptors and signatures, `throws`, annotations (their class,
    /// class and enum values), and in code the owners of field and method references, `new` and `instanceof`
    /// operands, class constants, method-handle owners and catch types. An array of a class is listed as
    /// `[Lpkg.Name;` in every dimension and as the class. A cast or an array creation is not a dependency.
    /// It includes the class itself where its code names it.
    pub references: BTreeSet<String>,
    /// The class as the type index reads class files.
    pub info: Option<super::model::ClassInfo>,
    pub fields: Vec<CompiledField>,
    /// In class-file order.
    pub methods: Vec<CompiledMethod>,
}

impl CompiledClass {
    pub fn field(&self, name: &str) -> Option<&CompiledField> {
        self.fields.iter().find(|field| field.name == name)
    }
    /// The lowest line any method has code on: where SpotBugs places findings about the whole class.
    pub fn first_line(&self) -> Option<usize> {
        self.methods.iter().filter_map(|method| method.line).min()
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u1(&mut self) -> Option<u8> {
        let value = *self.data.get(self.at)?;
        self.at += 1;
        Some(value)
    }
    fn u2(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    }
    fn u4(&mut self) -> Option<u32> {
        let bytes = self.data.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    fn skip(&mut self, count: usize) -> Option<()> {
        self.at = self.at.checked_add(count)?;
        (self.at <= self.data.len()).then_some(())
    }
}

#[derive(Clone, Copy)]
enum Constant<'a> {
    Utf8(&'a [u8]),
    Class(u16),
    Member(u16, u16),
    Call(u16, u16),
    Pair(u16, u16),
    Int(i32),
    /// A method handle: the field or method reference it holds.
    Handle(u16),
    Other,
}

struct Pool<'a>(Vec<Constant<'a>>);

impl<'a> Pool<'a> {
    fn utf8(&self, index: u16) -> Option<&'a [u8]> {
        match self.0.get(index as usize)? {
            Constant::Utf8(bytes) => Some(bytes),
            _ => None,
        }
    }
    fn text(&self, index: u16) -> Option<String> {
        std::str::from_utf8(self.utf8(index)?).ok().map(str::to_string)
    }
    fn class(&self, index: u16) -> Option<String> {
        match self.0.get(index as usize)? {
            Constant::Class(name) => Some(self.text(*name)?.replace('/', ".")),
            _ => None,
        }
    }
    fn int(&self, index: u16) -> Option<i32> {
        match self.0.get(index as usize)? {
            Constant::Int(value) => Some(*value),
            _ => None,
        }
    }
    /// The class a field, method or method handle reference names, as its constant pool index.
    fn owner_index(&self, index: u16) -> Option<u16> {
        match *self.0.get(index as usize)? {
            Constant::Member(class, _) | Constant::Call(class, _) => Some(class),
            Constant::Handle(target) => self.owner_index(target),
            _ => None,
        }
    }
    /// Adds the class a `Class` constant names to `refs`; an array type is added as `signature_classes` does.
    fn refer(&self, refs: &mut BTreeSet<String>, class: u16) {
        let Some(Constant::Class(name)) = self.0.get(class as usize) else { return };
        let Some(text) = self.text(*name) else { return };
        if text.starts_with('[') {
            signature_classes(&text, refs);
        } else {
            refs.insert(text.replace('/', "."));
        }
    }
    /// The class and name of a field reference.
    fn member(&self, index: u16) -> Option<(String, String)> {
        let Constant::Member(class, pair) = *self.0.get(index as usize)? else { return None };
        let Constant::Pair(name, _) = *self.0.get(pair as usize)? else { return None };
        Some((self.class(class)?, self.text(name)?))
    }
    /// A method reference of a class or an interface.
    fn call(&self, index: u16) -> Option<Call> {
        let Constant::Call(class, pair) = *self.0.get(index as usize)? else { return None };
        let Constant::Pair(name, descriptor) = *self.0.get(pair as usize)? else { return None };
        Some(Call { owner: self.class(class)?, name: self.text(name)?, descriptor: self.text(descriptor)? })
    }
}

fn pool<'a>(reader: &mut Reader<'a>) -> Option<Pool<'a>> {
    let count = reader.u2()? as usize;
    let mut found = Vec::with_capacity(count);
    found.push(Constant::Other);
    while found.len() < count {
        let entry = match reader.u1()? {
            1 => {
                let length = reader.u2()? as usize;
                let bytes = reader.data.get(reader.at..reader.at + length)?;
                reader.skip(length)?;
                Constant::Utf8(bytes)
            }
            7 => Constant::Class(reader.u2()?),
            9 => Constant::Member(reader.u2()?, reader.u2()?),
            10 | 11 => Constant::Call(reader.u2()?, reader.u2()?),
            12 => Constant::Pair(reader.u2()?, reader.u2()?),
            8 | 16 | 19 | 20 => {
                reader.skip(2)?;
                Constant::Other
            }
            15 => {
                reader.skip(1)?;
                Constant::Handle(reader.u2()?)
            }
            3 => Constant::Int(i32::from_be_bytes(reader.u4()?.to_be_bytes())),
            4 | 17 | 18 => {
                reader.skip(4)?;
                Constant::Other
            }
            5 | 6 => {
                reader.skip(8)?;
                found.push(Constant::Other);
                Constant::Other
            }
            _ => return None,
        };
        found.push(entry);
    }
    Some(Pool(found))
}

/// The classes a descriptor or a generic signature names (a field's, a method's, a class's), type arguments and
/// bounds included; type variables and primitives name none. An array of a class names the array type, in every
/// dimension, and the class.
fn signature_classes(text: &str, out: &mut BTreeSet<String>) {
    let bytes = text.as_bytes();
    let mut at = 0;
    if bytes.first() == Some(&b'<') {
        at = formals(bytes, 1, out);
    }
    while at < bytes.len() {
        at = match bytes[at] {
            b'(' | b')' | b'^' | b'V' => at + 1,
            _ => type_signature(bytes, at, out),
        };
    }
}

fn formals(bytes: &[u8], mut at: usize, out: &mut BTreeSet<String>) -> usize {
    while at < bytes.len() && bytes[at] != b'>' {
        while at < bytes.len() && bytes[at] != b':' {
            at += 1;
        }
        while bytes.get(at) == Some(&b':') {
            at += 1;
            if matches!(bytes.get(at), Some(b'L' | b'T' | b'[')) {
                at = type_signature(bytes, at, out);
            }
        }
    }
    at + 1
}

fn type_signature(bytes: &[u8], at: usize, out: &mut BTreeSet<String>) -> usize {
    match bytes.get(at) {
        Some(b'L') => class_signature(bytes, at + 1, out),
        Some(b'T') => bytes[at..].iter().position(|byte| *byte == b';').map_or(bytes.len(), |end| at + end + 1),
        Some(b'[') => {
            let dimensions = bytes[at..].iter().take_while(|byte| **byte == b'[').count();
            let end = type_signature(bytes, at + dimensions, out);
            // ArchUnit lists an array type of a class as a dependency target of its own, in every dimension.
            if bytes.get(at + dimensions) == Some(&b'L') {
                let component = String::from_utf8_lossy(&bytes[at + dimensions + 1..end - 1]);
                let component = component.split('<').next().unwrap_or_default().replace('/', ".");
                for depth in 1..=dimensions {
                    out.insert(format!("{}L{component};", "[".repeat(depth)));
                }
            }
            end
        }
        _ => at + 1,
    }
}

/// After the `L` of a class type: `pkg/Outer<Args>.Inner<Args>;` names `pkg.Outer$Inner`.
fn class_signature(bytes: &[u8], mut at: usize, out: &mut BTreeSet<String>) -> usize {
    let mut name = String::new();
    while at < bytes.len() {
        let start = at;
        while at < bytes.len() && !matches!(bytes[at], b'<' | b';' | b'.') {
            at += 1;
        }
        name.push_str(&String::from_utf8_lossy(&bytes[start..at]).replace('/', "."));
        if bytes.get(at) == Some(&b'<') {
            at += 1;
            while at < bytes.len() && bytes[at] != b'>' {
                at = match bytes[at] {
                    b'*' => at + 1,
                    b'+' | b'-' => type_signature(bytes, at + 1, out),
                    _ => type_signature(bytes, at, out),
                };
            }
            at += 1;
        }
        match bytes.get(at) {
            Some(b'.') => {
                name.push('$');
                at += 1;
            }
            _ => {
                at += 1;
                break;
            }
        }
    }
    out.insert(name);
    at
}

/// Reads an element value: the classes it names go to `refs`; an `int` constant is given back.
fn element(reader: &mut Reader, pool: &Pool, refs: &mut BTreeSet<String>) -> Option<Option<i32>> {
    match reader.u1()? {
        b'I' => Some(pool.int(reader.u2()?)),
        tag @ (b'e' | b'c') => {
            if let Some(text) = pool.text(reader.u2()?) {
                signature_classes(&text, refs);
            }
            if tag == b'e' {
                reader.skip(2)?;
            }
            Some(None)
        }
        b'@' => annotation(reader, pool, refs).map(|_| None),
        b'[' => {
            for _ in 0..reader.u2()? {
                element(reader, pool, refs)?;
            }
            Some(None)
        }
        _ => {
            reader.skip(2)?;
            Some(None)
        }
    }
}

/// Reads one annotation: its type index and the `k` int it gives, if any. The classes it names go to `refs`.
fn annotation(reader: &mut Reader, pool: &Pool, refs: &mut BTreeSet<String>) -> Option<(u16, Option<i32>)> {
    let kind = reader.u2()?;
    if let Some(text) = pool.text(kind) {
        signature_classes(&text, refs);
    }
    let mut k = None;
    for _ in 0..reader.u2()? {
        let name = pool.utf8(reader.u2()?);
        let value = element(reader, pool, refs)?;
        if name == Some(b"k") {
            k = value;
        }
    }
    Some((kind, k))
}

/// The names of the annotations an annotations attribute lists, with dots, and whether `@lombok.Generated` is one.
/// The classes they name go to `refs`; `kotlin` gets the `k` of `@kotlin.Metadata`.
fn marked(reader: &mut Reader, pool: &Pool, names: &mut Vec<String>, refs: &mut BTreeSet<String>, kotlin: &mut Option<i32>) -> Option<bool> {
    let mut found = false;
    for _ in 0..reader.u2()? {
        let (kind, k) = annotation(reader, pool, refs)?;
        let kind = pool.utf8(kind);
        found |= kind == Some(GENERATED);
        if kind == Some(b"Lkotlin/Metadata;") {
            *kotlin = k;
        }
        let text = kind.and_then(|kind| std::str::from_utf8(kind).ok()).unwrap_or_default();
        names.push(text.trim_start_matches('L').trim_end_matches(';').replace('/', "."));
    }
    Some(found)
}

/// A `Runtime*ParameterAnnotations` attribute: only the classes its annotations name.
fn parameter_annotations(reader: &mut Reader, pool: &Pool, refs: &mut BTreeSet<String>) -> Option<()> {
    for _ in 0..reader.u1()? {
        for _ in 0..reader.u2()? {
            annotation(reader, pool, refs)?;
        }
    }
    Some(())
}

/// A `Runtime*TypeAnnotations` attribute: only the classes its annotations name.
fn type_annotations(reader: &mut Reader, pool: &Pool, refs: &mut BTreeSet<String>) -> Option<()> {
    for _ in 0..reader.u2()? {
        match reader.u1()? {
            0x00 | 0x01 | 0x16 => reader.skip(1)?,
            0x10 | 0x11 | 0x12 | 0x17 | 0x42..=0x46 => reader.skip(2)?,
            0x13..=0x15 => {}
            0x40 | 0x41 => {
                let entries = reader.u2()? as usize;
                reader.skip(entries * 6)?;
            }
            0x47..=0x4b => reader.skip(3)?,
            _ => return None,
        }
        let steps = reader.u1()? as usize;
        reader.skip(steps * 2)?;
        annotation(reader, pool, refs)?;
    }
    Some(())
}

const ANNOTATIONS: [&[u8]; 2] = [b"RuntimeInvisibleAnnotations", b"RuntimeVisibleAnnotations"];
const PARAMETER_ANNOTATIONS: [&[u8]; 2] = [b"RuntimeInvisibleParameterAnnotations", b"RuntimeVisibleParameterAnnotations"];
const TYPE_ANNOTATIONS: [&[u8]; 2] = [b"RuntimeInvisibleTypeAnnotations", b"RuntimeVisibleTypeAnnotations"];

/// How many bytes the instruction at `pc` takes.
fn width(code: &[u8], pc: usize) -> Option<usize> {
    let opcode = *code.get(pc)?;
    let word = |at: usize| code.get(at..at + 4).map(|bytes| i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    Some(match opcode {
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11 | 0x13 | 0x14 | 0x84 | 0x99..=0xa8 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0 | 0xc1 | 0xc6 | 0xc7 => 3,
        0xc5 => 4,
        0xb9 | 0xba | 0xc8 | 0xc9 => 5,
        0xc4 => if *code.get(pc + 1)? == 0x84 { 6 } else { 4 },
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

fn line_at(lines: &[(usize, usize)], pc: usize) -> usize {
    lines.iter().filter(|(start, _)| *start <= pc).max_by_key(|(start, _)| *start).map_or(0, |(_, line)| *line)
}

fn refs_of_owner(pool: &Pool, refs: &mut BTreeSet<String>, reference: u16) {
    if let Some(class) = pool.owner_index(reference) {
        pool.refer(refs, class);
    }
}

/// Reads a `Code` attribute: the field instructions with their lines, the lowest line and the first instruction's.
fn code(reader: &mut Reader, pool: &Pool, method: &mut CompiledMethod, refs: &mut BTreeSet<String>) -> Option<()> {
    reader.skip(4)?;
    let length = reader.u4()? as usize;
    let start = reader.at;
    reader.skip(length)?;
    let data = reader.data;
    let bytes = &data[start..start + length];
    for _ in 0..reader.u2()? {
        reader.skip(6)?;
        pool.refer(refs, reader.u2()?);
    }
    let mut lines = Vec::new();
    for _ in 0..reader.u2()? {
        let name = pool.utf8(reader.u2()?).unwrap_or_default();
        let size = reader.u4()? as usize;
        let end = reader.at + size;
        if name == b"LineNumberTable" {
            for _ in 0..reader.u2()? {
                lines.push((reader.u2()? as usize, reader.u2()? as usize));
            }
        }
        reader.at = end;
    }
    method.line = lines.iter().map(|(_, line)| *line).min();
    method.entry_line = (!lines.is_empty()).then(|| line_at(&lines, 0));
    let mut pc = 0;
    while pc < bytes.len() {
        let opcode = bytes[pc];
        let operand = || Some(u16::from_be_bytes([*bytes.get(pc + 1)?, *bytes.get(pc + 2)?]));
        match opcode {
            0x12 => pool.refer(refs, u16::from(*bytes.get(pc + 1)?)),
            // ArchUnit records `new`, `instanceof` and class constants, not `checkcast` or array creation.
            0x13 | 0xbb | 0xc1 => pool.refer(refs, operand()?),
            0xb2..=0xb9 => refs_of_owner(pool, refs, operand()?),
            _ => {}
        }
        if (0xb2..=0xb5).contains(&opcode) {
            let index = u16::from_be_bytes([*bytes.get(pc + 1)?, *bytes.get(pc + 2)?]);
            if let Some((owner, name)) = pool.member(index) {
                let (store, is_static) = (opcode == 0xb3 || opcode == 0xb5, opcode <= 0xb3);
                method.accesses.push(Access { owner, name, store, is_static, line: line_at(&lines, pc) });
            }
        } else if opcode == 0x2a || (opcode == 0x19 && bytes.get(pc + 1) == Some(&0)) {
            method.loads_this = true;
        } else if (0xb6..=0xb9).contains(&opcode) {
            let index = u16::from_be_bytes([*bytes.get(pc + 1)?, *bytes.get(pc + 2)?]);
            method.calls.extend(pool.call(index));
        }
        pc += width(bytes, pc)?;
    }
    Some(())
}

/// One class file: its binary name, with dots, and its members.
pub fn parse(data: &[u8]) -> Option<(String, CompiledClass)> {
    let mut reader = Reader { data, at: 0 };
    if reader.u4()? != 0xCAFE_BABE {
        return None;
    }
    reader.skip(4)?;
    let pool = pool(&mut reader)?;
    let access = reader.u2()?;
    let name = pool.class(reader.u2()?)?;
    let superclass = pool.class(reader.u2()?);
    let mut interfaces = Vec::new();
    for _ in 0..reader.u2()? {
        interfaces.extend(pool.class(reader.u2()?));
    }
    let mut class = CompiledClass { access, superclass, interfaces, ..CompiledClass::default() };
    class.references.extend(class.superclass.iter().chain(&class.interfaces).cloned());
    let mut refs = BTreeSet::new();
    let mut scratch = None;
    for _ in 0..reader.u2()? {
        let access = reader.u2()?;
        let (name, descriptor) = (pool.text(reader.u2()?)?, pool.text(reader.u2()?)?);
        signature_classes(&descriptor, &mut refs);
        let (mut constant, mut generated, mut annotations) = (false, false, Vec::new());
        for _ in 0..reader.u2()? {
            let attribute = pool.utf8(reader.u2()?).unwrap_or_default();
            constant |= attribute == b"ConstantValue";
            let size = reader.u4()? as usize;
            let end = reader.at + size;
            if ANNOTATIONS.contains(&attribute) {
                generated |= marked(&mut reader, &pool, &mut annotations, &mut refs, &mut scratch)?;
            } else if attribute == b"Signature" {
                signature_classes(&pool.text(reader.u2()?).unwrap_or_default(), &mut refs);
            } else if TYPE_ANNOTATIONS.contains(&attribute) {
                type_annotations(&mut reader, &pool, &mut refs)?;
            }
            reader.at = end;
        }
        class.fields.push(CompiledField { name, descriptor, access, constant, generated, annotations });
    }
    for _ in 0..reader.u2()? {
        let access = reader.u2()?;
        let (name, descriptor) = (pool.text(reader.u2()?)?, pool.text(reader.u2()?)?);
        signature_classes(&descriptor, &mut refs);
        let mut method = CompiledMethod { name, descriptor, access, generated: false, line: None, entry_line: None, accesses: Vec::new(), calls: Vec::new(), loads_this: false, annotations: Vec::new() };
        for _ in 0..reader.u2()? {
            let attribute = pool.utf8(reader.u2()?).unwrap_or_default();
            let size = reader.u4()? as usize;
            let end = reader.at + size;
            if attribute == b"Code" {
                code(&mut reader, &pool, &mut method, &mut refs)?;
            } else if ANNOTATIONS.contains(&attribute) {
                method.generated |= marked(&mut reader, &pool, &mut method.annotations, &mut refs, &mut scratch)?;
            } else if attribute == b"Signature" {
                signature_classes(&pool.text(reader.u2()?).unwrap_or_default(), &mut refs);
            } else if attribute == b"Exceptions" {
                for _ in 0..reader.u2()? {
                    pool.refer(&mut refs, reader.u2()?);
                }
            } else if PARAMETER_ANNOTATIONS.contains(&attribute) {
                parameter_annotations(&mut reader, &pool, &mut refs)?;
            } else if TYPE_ANNOTATIONS.contains(&attribute) {
                type_annotations(&mut reader, &pool, &mut refs)?;
            }
            reader.at = end;
        }
        class.methods.push(method);
    }
    let (mut inner_outer, mut enclosing) = (None, None);
    for _ in 0..reader.u2()? {
        let attribute = pool.utf8(reader.u2()?).unwrap_or_default();
        let size = reader.u4()? as usize;
        let end = reader.at + size;
        if ANNOTATIONS.contains(&attribute) {
            class.generated |= marked(&mut reader, &pool, &mut class.annotations, &mut refs, &mut class.kotlin_kind)?;
        } else if TYPE_ANNOTATIONS.contains(&attribute) {
            type_annotations(&mut reader, &pool, &mut refs)?;
        } else if attribute == b"Signature" {
            signature_classes(&pool.text(reader.u2()?).unwrap_or_default(), &mut refs);
        } else if attribute == b"SourceFile" {
            class.source_file = pool.text(reader.u2()?);
        } else if attribute == b"EnclosingMethod" {
            enclosing = pool.class(reader.u2()?);
        } else if attribute == b"BootstrapMethods" {
            for _ in 0..reader.u2()? {
                reader.skip(2)?;
                for _ in 0..reader.u2()? {
                    refs_of_owner(&pool, &mut refs, reader.u2()?);
                }
            }
        } else if attribute == b"InnerClasses" {
            for _ in 0..reader.u2()? {
                let (inner, outer) = (pool.class(reader.u2()?), pool.class(reader.u2()?));
                reader.skip(2)?;
                let access = reader.u2()?;
                if inner.as_ref() == Some(&name) {
                    class.nested = Some(access);
                    inner_outer = outer;
                } else if outer.as_ref() == Some(&name) {
                    class.members.extend(inner);
                }
            }
        }
        reader.at = end;
    }
    class.outer = inner_outer.or(enclosing);
    class.references.extend(refs);
    Some((name, class))
}

fn class_files(directory: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            class_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "class") {
            out.push(path);
        }
    }
}

/// Every class file under the directories, by binary name with dots. The first directory that holds a class wins.
pub fn read(directories: &[PathBuf]) -> HashMap<String, CompiledClass> {
    let mut files = Vec::new();
    for directory in directories {
        class_files(directory, &mut files);
    }
    let parsed: Vec<(String, CompiledClass)> = files
        .par_iter()
        .filter_map(|file| {
            let data = std::fs::read(file).ok()?;
            let (name, mut class) = parse(&data)?;
            if class.generated || class.methods.iter().any(|method| method.generated) {
                class.info = super::classfile::parse(&data);
            }
            Some((name, class))
        })
        .collect();
    let mut classes = HashMap::new();
    for (name, class) in parsed {
        classes.entry(name).or_insert(class);
    }
    classes
}

/// A method's erased parameter types the way SpotBugs prints them: simple binary names, `[]` for arrays.
pub fn shown_parameters(descriptor: &str) -> Vec<String> {
    let inside = descriptor.strip_prefix('(').and_then(|rest| rest.split_once(')')).map_or("", |(inside, _)| inside);
    let mut shown = Vec::new();
    let mut letters = inside.chars().peekable();
    while letters.peek().is_some() {
        let mut arrays = 0;
        while letters.next_if_eq(&'[').is_some() {
            arrays += 1;
        }
        let base = match letters.next() {
            Some('L') => {
                let name: String = letters.by_ref().take_while(|letter| *letter != ';').collect();
                name.rsplit('/').next().unwrap_or_default().to_string()
            }
            Some(letter) => primitive(letter).to_string(),
            None => break,
        };
        shown.push(format!("{base}{}", "[]".repeat(arrays)));
    }
    shown
}

fn primitive(letter: char) -> &'static str {
    match letter {
        'Z' => "boolean",
        'B' => "byte",
        'C' => "char",
        'S' => "short",
        'I' => "int",
        'J' => "long",
        'F' => "float",
        'D' => "double",
        _ => "void",
    }
}
