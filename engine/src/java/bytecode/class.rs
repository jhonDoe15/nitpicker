//! A class file decoded into what ASM's `ClassNode` gives after `ClassReader.accept`: the header, the attributes the
//! Java passes read, fields and methods with their annotations, and each method's code as a node list (`code`).
use super::annotations::{self, Annotation, Element};
use super::code::{self, Code};
use super::pool::{Const, Malformed, Pool, Read};
use std::sync::Arc;

pub const ACC_ENUM: u32 = 0x4000;
pub const ACC_STATIC: u32 = 0x0008;
pub const ACC_NATIVE: u32 = 0x0100;
pub const ACC_ABSTRACT: u32 = 0x0400;
pub const ACC_SYNTHETIC: u32 = 0x1000;
/// ASM's pseudo access flags for the `Record` and `Deprecated` attributes.
pub const ACC_RECORD: u32 = 0x10000;
pub const ACC_DEPRECATED: u32 = 0x20000;

/// ASM's parsing options with the same meaning: what `accept` leaves out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// `SKIP_CODE`: no method bodies.
    pub skip_code: bool,
    /// `SKIP_DEBUG`: no source file, line numbers, local variables or method parameters.
    pub skip_debug: bool,
    /// `SKIP_FRAMES`: no stack map frame nodes (and no labels that only frames need).
    pub skip_frames: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnerClass {
    pub name: Arc<str>,
    pub outer_name: Option<Arc<str>>,
    pub inner_name: Option<Arc<str>>,
    pub access: u16,
}

#[derive(Debug, Default)]
pub struct Field {
    pub access: u32,
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub signature: Option<Arc<str>>,
    /// The `ConstantValue` attribute.
    pub value: Option<Const>,
    pub visible_annotations: Vec<Annotation>,
    pub invisible_annotations: Vec<Annotation>,
}

#[derive(Debug, Default)]
pub struct Method {
    pub access: u32,
    pub name: Arc<str>,
    pub desc: Arc<str>,
    pub signature: Option<Arc<str>>,
    pub exceptions: Vec<Arc<str>>,
    /// The `MethodParameters` attribute: name and access flags.
    pub parameters: Vec<(Option<Arc<str>>, u16)>,
    pub visible_annotations: Vec<Annotation>,
    pub invisible_annotations: Vec<Annotation>,
    /// One list per parameter of the descriptor; empty when no parameter has a visible annotation.
    pub visible_parameter_annotations: Vec<Vec<Annotation>>,
    pub invisible_parameter_annotations: Vec<Vec<Annotation>>,
    pub annotation_default: Option<Element>,
    /// The body; `None` for a method without a `Code` attribute and under `skip_code`.
    pub code: Option<Code>,
}

#[derive(Debug, Default)]
pub struct ClassFile {
    pub minor: u16,
    pub major: u16,
    pub access: u32,
    pub name: Arc<str>,
    pub signature: Option<Arc<str>>,
    pub super_name: Option<Arc<str>>,
    pub interfaces: Vec<Arc<str>>,
    pub source_file: Option<Arc<str>>,
    /// The `SourceDebugExtension` attribute (for Kotlin, the SMAP).
    pub source_debug: Option<String>,
    /// The `EnclosingMethod` attribute.
    pub outer_class: Option<Arc<str>>,
    pub outer_method: Option<Arc<str>>,
    pub outer_method_desc: Option<Arc<str>>,
    pub inner_classes: Vec<InnerClass>,
    pub visible_annotations: Vec<Annotation>,
    pub invisible_annotations: Vec<Annotation>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
}

/// The attributes of a class, field or method that share a reader.
#[derive(Default)]
struct Common {
    signature: Option<Arc<str>>,
    flags: u32,
    visible: Vec<Annotation>,
    invisible: Vec<Annotation>,
}

impl Common {
    /// Reads the attribute when it is one of the shared ones.
    fn take(&mut self, pool: &Pool, name: &str, at: usize) -> Read<bool> {
        match name {
            "Signature" => self.signature = pool.optional_text(at)?,
            "Deprecated" => self.flags |= ACC_DEPRECATED,
            "Synthetic" => self.flags |= ACC_SYNTHETIC,
            "RuntimeVisibleAnnotations" => self.visible = annotations::list(pool, at)?,
            "RuntimeInvisibleAnnotations" => self.invisible = annotations::list(pool, at)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// Calls `visit(name, body offset, length)` for each attribute of the table at `at`; returns the offset after it.
pub(super) fn attributes(pool: &Pool, at: usize, mut visit: impl FnMut(&str, usize, usize) -> Read<()>) -> Read<usize> {
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let name = pool.text(at_now)?;
        let length = pool.length(at_now + 2)?;
        visit(&name, at_now + 6, length)?;
        at_now += 6 + length;
    }
    Ok(at_now)
}

/// Skips a field or method table and returns the offset after it.
pub(super) fn skip_members(pool: &Pool, at: usize) -> Read<usize> {
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        at_now = attributes(pool, at_now + 6, |_, _, _| Ok(()))?;
    }
    Ok(at_now)
}

/// Reads the field or method table at `at`, and gives the offset after it.
fn members<T>(pool: &Pool, at: usize, read: impl Fn(usize) -> Read<(T, usize)>) -> Read<(Vec<T>, usize)> {
    let mut found = Vec::new();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let (member, end) = read(at_now)?;
        found.push(member);
        at_now = end;
    }
    Ok((found, at_now))
}

impl ClassFile {
    /// `new ClassReader(bytes).accept(node, options)`. An error means ASM throws for this class file.
    pub fn read(data: &[u8], options: Options) -> Read<ClassFile> {
        let mut pool = Pool::new(data)?;
        let header = pool.header;
        let interfaces_at = header + 8;
        let interface_count = usize::from(pool.u2(header + 6)?);
        let fields_at = interfaces_at + 2 * interface_count;
        let methods_at = skip_members(&pool, fields_at)?;
        let attributes_at = skip_members(&pool, methods_at)?;
        let mut class = ClassFile {
            minor: pool.u2(4)?,
            major: pool.u2(6)?,
            ..ClassFile::default()
        };
        let (common, bootstrap) = class.attributes(&pool, attributes_at)?;
        if pool.dynamic && bootstrap.is_none() {
            return Err(Malformed("dynamic constant without bootstrap methods"));
        }
        pool.bootstrap = bootstrap.unwrap_or_default();
        if options.skip_debug {
            class.source_file = None;
            class.source_debug = None;
        }
        class.access = u32::from(pool.u2(header)?) | common.flags;
        class.name = pool.class(header + 2)?;
        class.super_name = pool.optional_class(header + 4)?;
        class.interfaces = (0..interface_count)
            .map(|at| pool.class(interfaces_at + 2 * at))
            .collect::<Read<_>>()?;
        class.signature = common.signature;
        class.visible_annotations = common.visible;
        class.invisible_annotations = common.invisible;
        let (fields, end) = members(&pool, fields_at, |at| field(&pool, at))?;
        class.fields = fields;
        (class.methods, _) = members(&pool, end, |at| method(&pool, at, options))?;
        Ok(class)
    }

    /// Reads the class's own attributes; gives the shared ones and where the bootstrap methods are.
    fn attributes(&mut self, pool: &Pool, at: usize) -> Read<(Common, Option<Vec<usize>>)> {
        let mut common = Common::default();
        let mut bootstrap = None;
        attributes(pool, at, |name, at, length| {
            if common.take(pool, name, at)? {
                return Ok(());
            }
            match name {
                "SourceFile" => self.source_file = pool.optional_text(at)?,
                "SourceDebugExtension" => self.source_debug = Some(debug_extension(pool.data, at, length)?),
                "Record" => common.flags |= ACC_RECORD,
                "EnclosingMethod" => {
                    self.outer_class = pool.optional_class(at)?;
                    let method = pool.u2(at + 2)?;
                    if method != 0 {
                        let pair = pool.entry(method)?;
                        self.outer_method = pool.optional_text(pair)?;
                        self.outer_method_desc = pool.optional_text(pair + 2)?;
                    }
                }
                "InnerClasses" => self.inner_classes = inner_classes(pool, at)?,
                "BootstrapMethods" if bootstrap.is_none() => bootstrap = Some(bootstrap_methods(pool, at)?),
                _ => {}
            }
            Ok(())
        })?;
        Ok((common, bootstrap))
    }

    /// ASM's `ClassNode.version`: `minor << 16 | major` as a signed int.
    pub fn version(&self) -> i32 {
        (u32::from(self.minor) << 16 | u32::from(self.major)) as i32
    }
}

fn debug_extension(data: &[u8], at: usize, length: usize) -> Read<String> {
    super::pool::decode(data, at, length)
}

fn inner_classes(pool: &Pool, at: usize) -> Read<Vec<InnerClass>> {
    let entry = |position: usize| {
        let at = at + 2 + 8 * position;
        let (outer_name, inner_name) = (pool.optional_class(at + 2)?, pool.optional_text(at + 4)?);
        Ok(InnerClass {
            name: pool.class(at)?,
            outer_name,
            inner_name,
            access: pool.u2(at + 6)?,
        })
    };
    (0..usize::from(pool.u2(at)?)).map(entry).collect()
}

fn bootstrap_methods(pool: &Pool, at: usize) -> Read<Vec<usize>> {
    let mut offsets = Vec::new();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        offsets.push(at_now);
        at_now += 4 + 2 * usize::from(pool.u2(at_now + 2)?);
    }
    Ok(offsets)
}

fn field(pool: &Pool, at: usize) -> Read<(Field, usize)> {
    let mut field = Field {
        name: pool.text(at + 2)?,
        desc: pool.text(at + 4)?,
        ..Field::default()
    };
    let mut common = Common::default();
    let end = attributes(pool, at + 6, |name, at, _| {
        if !common.take(pool, name, at)? && name == "ConstantValue" {
            let index = pool.u2(at)?;
            field.value = if index == 0 { None } else { Some(pool.constant(index)?) };
        }
        Ok(())
    })?;
    field.access = u32::from(pool.u2(at)?) | common.flags;
    field.signature = common.signature;
    field.visible_annotations = common.visible;
    field.invisible_annotations = common.invisible;
    Ok((field, end))
}

/// `MethodNode.visitParameterAnnotation`: one list per parameter of the descriptor.
fn by_parameter(desc: &str, found: Vec<(usize, Annotation)>) -> Read<Vec<Vec<Annotation>>> {
    if found.is_empty() {
        return Ok(Vec::new());
    }
    let mut lists = vec![Vec::new(); super::descriptor::argument_count(desc)];
    for (parameter, annotation) in found {
        lists
            .get_mut(parameter)
            .ok_or(Malformed("annotation on a parameter the descriptor lacks"))?
            .push(annotation);
    }
    Ok(lists)
}

fn method(pool: &Pool, at: usize, options: Options) -> Read<(Method, usize)> {
    let mut method = Method {
        name: pool.text(at + 2)?,
        desc: pool.text(at + 4)?,
        ..Method::default()
    };
    let mut common = Common::default();
    let mut code_at = None;
    let (mut visible, mut invisible) = (Vec::new(), Vec::new());
    let end = attributes(pool, at + 6, |name, at, length| {
        if common.take(pool, name, at)? {
            return Ok(());
        }
        match name {
            "Code" if !options.skip_code => code_at = Some((at, length)),
            "Exceptions" => {
                let count = usize::from(pool.u2(at)?);
                method.exceptions = (0..count)
                    .map(|position| pool.class(at + 2 + 2 * position))
                    .collect::<Read<_>>()?;
            }
            "AnnotationDefault" => method.annotation_default = Some(annotations::element(pool, at, 0)?.0),
            "RuntimeVisibleParameterAnnotations" => visible = annotations::parameters(pool, at)?,
            "RuntimeInvisibleParameterAnnotations" => invisible = annotations::parameters(pool, at)?,
            "MethodParameters" if !options.skip_debug => {
                let entry = |position: usize| {
                    Ok((
                        pool.optional_text(at + 1 + 4 * position)?,
                        pool.u2(at + 3 + 4 * position)?,
                    ))
                };
                method.parameters = (0..usize::from(pool.u1(at)?)).map(entry).collect::<Read<_>>()?;
            }
            _ => {}
        }
        Ok(())
    })?;
    method.access = u32::from(pool.u2(at)?) | common.flags;
    method.signature = common.signature;
    method.visible_annotations = common.visible;
    method.invisible_annotations = common.invisible;
    method.visible_parameter_annotations = by_parameter(&method.desc, visible)?;
    method.invisible_parameter_annotations = by_parameter(&method.desc, invisible)?;
    if let Some((code_at, length)) = code_at {
        method.code = Some(code::read(pool, code_at, length, options)?);
    }
    Ok((method, end))
}
