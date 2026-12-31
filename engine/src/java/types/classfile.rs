//! Reads a class file into the type model.
use super::model::{ClassInfo, Type, flag};
use super::typemarks::{self, Inner};
use attributes::Attributes;
pub(super) use generic::{Member, signatures};
use members::{FieldMarks, MethodMarks, flags_of, member_flags, names, text};
use pool::Pool;
use signature::Signature;

mod attributes;
mod generic;
mod members;
mod pool;
mod signature;

/// Reads the big-endian numbers of a class file.
pub(super) struct Reader<'a> {
    pub(super) data: &'a [u8],
    pub(super) at: usize,
}

impl Reader<'_> {
    pub(super) fn u1(&mut self) -> Option<u8> {
        let value = *self.data.get(self.at)?;
        self.at += 1;
        Some(value)
    }
    pub(super) fn u2(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    }
    pub(super) fn u4(&mut self) -> Option<u32> {
        let bytes = self.data.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    pub(super) fn skip(&mut self, count: usize) -> Option<()> {
        self.at = self.at.checked_add(count)?;
        (self.at <= self.data.len()).then_some(())
    }
}

pub(super) const ACC_STATIC: u16 = 0x0008;
pub(super) const ACC_PRIVATE: u16 = 0x0002;
const ACC_INTERFACE: u16 = 0x0200;
pub(super) const ACC_ABSTRACT: u16 = 0x0400;
const ACC_VARARGS: u16 = 0x0080;
const ACC_SYNTHETIC: u16 = 0x1000;
const ACC_ENUM: u16 = 0x4000;

pub fn dotted(internal: &str) -> String {
    internal.replace(['/', '$'], ".")
}

/// A class file being read, with its constant pool.
struct Input<'a> {
    reader: Reader<'a>,
    pool: Pool<'a>,
}

impl<'a> Input<'a> {
    /// Reads up to the end of the constant pool.
    fn open(data: &'a [u8]) -> Option<Input<'a>> {
        let mut reader = Reader { data, at: 0 };
        if reader.u4()? != 0xCAFE_BABE {
            return None;
        }
        reader.skip(4)?;
        let pool = Pool::read(&mut reader)?;
        Some(Input { reader, pool })
    }
}

/// How a class file's parameters are named.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum ParameterNames {
    /// As the class file gives them.
    #[default]
    Written,
    /// `arg0`, `arg1`, ... (`--synthetic-parameter-names`).
    Synthetic,
}

impl ParameterNames {
    pub fn of(request: &crate::engine::request::Request) -> ParameterNames {
        if request.on("--synthetic-parameter-names") {
            ParameterNames::Synthetic
        } else {
            ParameterNames::Written
        }
    }
}

/// A class being built, with what has to wait until its own attributes are read.
struct ClassReader<'a> {
    class: ClassInfo,
    internal: &'a str,
    parameter_names: ParameterNames,
    field_marks: Vec<FieldMarks<'a>>,
    method_marks: Vec<MethodMarks<'a>>,
}

impl<'a> ClassReader<'a> {
    fn header(input: &mut Input<'a>, access: u16, names: ParameterNames) -> Option<ClassReader<'a>> {
        let own = input.reader.u2()?;
        let internal = std::str::from_utf8(input.pool.internal(own)?).ok()?;
        let superclass = input.pool.class(input.reader.u2()?);
        let interfaces = (0..input.reader.u2()?)
            .map(|_| input.pool.class(input.reader.u2()?))
            .collect::<Option<Vec<_>>>()?;
        let class = ClassInfo {
            name: dotted(internal),
            package: internal
                .rsplit_once('/')
                .map_or_default(|(package, _)| package.replace('/', ".")),
            superclass,
            interfaces,
            is_interface: access & ACC_INTERFACE != 0,
            ..ClassInfo::default()
        };
        Some(ClassReader {
            class,
            internal,
            parameter_names: names,
            field_marks: Vec::new(),
            method_marks: Vec::new(),
        })
    }

    fn read_flags(&mut self, access: u16, found: &Attributes) {
        let kinds = [(ACC_ENUM, flag::ENUM), (0x2000, flag::ANNOTATION)];
        self.class.flags = member_flags(access, found) | flags_of(access, &kinds);
        if found.record {
            self.class.flags |= flag::RECORD;
        }
        if found.permitted.is_some() {
            self.class.flags |= flag::SEALED;
        }
    }

    /// Takes the flags the source gives a nested class, which only its `InnerClasses` entry holds.
    fn read_own_entry(&mut self, input: &Input, inner: &[(u16, u16)]) {
        let mut own = inner
            .iter()
            .filter(|(class, _)| input.pool.class(*class).as_ref() == Some(&self.class.name))
            .map(|(_, access)| *access);
        let first = own.next();
        self.class.outer_instance = Some(first.is_some_and(|access| access & ACC_STATIC == 0));
        let access = first.into_iter().chain(own).fold(0, |all, access| all | access);
        if access & ACC_PRIVATE != 0 {
            self.class.flags |= flag::PRIVATE;
        }
        if access & 0x0004 != 0 {
            self.class.flags = (self.class.flags & !flag::PUBLIC) | flag::PROTECTED;
        }
    }

    fn read_supertypes(&mut self, signature: Option<&[u8]>) {
        let class = &mut self.class;
        let Some(text) = signature else {
            let named = class.superclass.iter().chain(&class.interfaces);
            class.generic_supers = named.map(|name| Type::class(name)).collect();
            return;
        };
        let mut signature = Signature::new(text);
        class.type_parameters = signature.type_parameters().unwrap_or_default();
        class.written_bounds = std::mem::take(&mut signature.written_bounds);
        (class.generic_supers, class.bounded_supers) = signature.supertypes();
    }

    fn read_annotations(&mut self, input: &Input, found: &Attributes) {
        let class = &mut self.class;
        class.nullness_bounds = typemarks::marked_parameters(&found.type_marks, 0x00, 0x11);
        class.immutable_parameters = found
            .strict
            .iter()
            .filter_map(|at| class.type_parameters.get(*at as usize))
            .map(|(name, _)| name.clone())
            .collect();
        class.container_of = found
            .held
            .iter()
            .filter_map(|entry| input.pool.utf8(*entry))
            .map(text)
            .collect();
        class.targets = found.targets;
        class.incompatible = found.incompatible.iter().flatten().map(|name| text(name)).collect();
        class.required = found.required.iter().flatten().map(|name| text(name)).collect();
        class.class_annotations = names(&found.annotations);
        class.do_not_mock = found.do_not_mock.map(|written| {
            written
                .and_then(|index| input.pool.utf8(index))
                .map_or_else(|| "Create a real instance instead".to_string(), text)
        });
    }
}

/// The non-static classes among the `InnerClasses` entries, by internal name.
fn inner_classes(input: &Input, listed: &[(u16, u16)]) -> Inner {
    listed
        .iter()
        .filter(|(_, access)| access & ACC_STATIC == 0)
        .filter_map(|(class, _)| std::str::from_utf8(input.pool.internal(*class)?).ok())
        .map(str::to_string)
        .collect()
}

pub fn parse(data: &[u8], names: ParameterNames) -> Option<ClassInfo> {
    let mut input = Input::open(data)?;
    let access = input.reader.u2()?;
    let mut reader = ClassReader::header(&mut input, access, names)?;
    let enum_constants = reader.read_fields(&mut input)?;
    reader.class.enum_constants = (access & ACC_ENUM != 0).then_some(enum_constants);
    reader.read_methods(&mut input)?;
    let found = input.attributes()?;
    reader.read_flags(access, &found);
    reader.mark_members(&inner_classes(&input, &found.inner));
    reader.read_own_entry(&input, &found.inner);
    reader.read_supertypes(found.signature);
    reader.read_annotations(&input, &found);
    reader.class.permitted = found
        .permitted
        .map(|listed| listed.into_iter().filter_map(|class| input.pool.class(class)).collect());
    reader.class.record_components = found.components;
    Some(reader.class)
}

/// The erased type a field descriptor stands for.
pub fn descriptor_type(descriptor: &str) -> Option<Type> {
    Signature::new(descriptor.as_bytes()).kind()
}

/// The parameter types and the return type a method descriptor stands for.
pub fn descriptor_method(descriptor: &str) -> Option<(Vec<Type>, Type)> {
    let (_, parameters, returns) = Signature::new(descriptor.as_bytes()).method()?;
    Some((parameters, returns))
}
