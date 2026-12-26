//! `web/UntypedTypes.java` on ArchUnit's model of generic types (`JavaType`): a type variable is the declaration it
//! names (the method's own, else its class's, else an enclosing class's), so two variables are equal only when they
//! are the same declaration, as ArchUnit's are. A scope maps type variable names to what they are bound to.
use super::super::Classes;
use super::super::signature::{JType, Parameter};
use crate::java::types::compiled::{CompiledField, CompiledMethod};
use std::collections::BTreeMap;
use std::rc::Rc;

const OBJECT: &str = "java.lang.Object";
const ACC_INTERFACE: u16 = 0x0200;
const DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    /// A class, an array class (`[Lp.A;`, `[I`) or a primitive (`int`).
    Class(String),
    Parameterized(String, Vec<Ty>),
    /// A type variable: its name and its declaration (a class, `class#method descriptor`, or none found).
    Variable(String, String),
    Wildcard(Vec<Ty>, Vec<Ty>),
    GenericArray(Box<Ty>),
}

#[derive(Clone)]
pub struct Bound {
    pub ty: Ty,
    pub scope: Rc<Scope>,
}

pub type Scope = BTreeMap<String, Bound>;

pub fn primitive(letter: char) -> &'static str {
    match letter {
        'B' => "byte",
        'C' => "char",
        'D' => "double",
        'F' => "float",
        'I' => "int",
        'J' => "long",
        'S' => "short",
        'Z' => "boolean",
        _ => "void",
    }
}

fn array_of(raw: &str) -> String {
    let letter = match raw {
        "byte" => "B",
        "char" => "C",
        "double" => "D",
        "float" => "F",
        "int" => "I",
        "long" => "J",
        "short" => "S",
        "boolean" => "Z",
        _ if raw.starts_with('[') => return format!("[{raw}"),
        _ => return format!("[L{raw};"),
    };
    format!("[{letter}")
}

/// ArchUnit's `ensureCanonicalArrayTypeName`: `[Lp.A;` as `p.A[]`.
pub fn canonical(name: &str) -> String {
    let dimensions = name.chars().take_while(|letter| *letter == '[').count();
    if dimensions == 0 {
        return name.to_string();
    }
    let rest = &name[dimensions..];
    let base = rest
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .map_or_else(
            || primitive(rest.chars().next().unwrap_or('V')).to_string(),
            str::to_string,
        );
    format!("{base}{}", "[]".repeat(dimensions))
}

/// ArchUnit's `getName` of a type.
pub fn name(ty: &Ty) -> String {
    let joined = |types: &[Ty], separator: &str| {
        types
            .iter()
            .map(|ty| canonical(&name(ty)))
            .collect::<Vec<_>>()
            .join(separator)
    };
    match ty {
        Ty::Class(raw) => raw.clone(),
        Ty::Parameterized(raw, arguments) => format!("{raw}<{}>", joined(arguments, ", ")),
        Ty::Variable(variable, _) => variable.clone(),
        Ty::Wildcard(upper, lower) => {
            let upper = if upper.is_empty() {
                String::new()
            } else {
                format!(" extends {}", joined(upper, " & "))
            };
            let lower = if lower.is_empty() {
                String::new()
            } else {
                format!(" super {}", joined(lower, " & "))
            };
            format!("?{upper}{lower}")
        }
        Ty::GenericArray(component) => format!("{}[]", name(component)),
    }
}

/// The type parameter declarations a member's types can name, innermost first.
pub struct Context {
    declarations: Vec<(String, Vec<String>)>,
}

impl Classes {
    pub fn class_context(&self, class: &str) -> Context {
        let mut declarations = Vec::new();
        let mut current = Some(class.to_string());
        let mut seen = std::collections::HashSet::new();
        while let Some(name) = current.filter(|name| seen.insert(name.clone())) {
            declarations.push((
                name.clone(),
                self.type_parameters(&name).into_iter().map(|(name, _)| name).collect(),
            ));
            current = self.class(&name).and_then(|found| found.outer.clone());
        }
        Context { declarations }
    }

    pub fn method_context(&self, class: &str, method: &CompiledMethod) -> Context {
        let mut context = self.class_context(class);
        let own = super::super::world::method_types(method)
            .0
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        context
            .declarations
            .insert(0, (format!("{class}#{}{}", method.name, method.descriptor), own));
        context
    }

    pub fn convert(&self, context: &Context, ty: &JType) -> Ty {
        match ty {
            JType::Primitive(letter) => Ty::Class(primitive(*letter).to_string()),
            JType::Class(raw, arguments) if arguments.is_empty() => Ty::Class(raw.clone()),
            JType::Class(raw, arguments) => Ty::Parameterized(
                raw.clone(),
                arguments
                    .iter()
                    .map(|argument| self.convert(context, argument))
                    .collect(),
            ),
            JType::Variable(variable) => {
                let declared = context.declarations.iter().find(|(_, names)| names.contains(variable));
                Ty::Variable(
                    variable.clone(),
                    declared.map_or_else(String::new, |(declaration, _)| declaration.clone()),
                )
            }
            JType::Wildcard(upper, lower) => {
                let convert = |types: &[JType]| types.iter().map(|ty| self.convert(context, ty)).collect();
                Ty::Wildcard(convert(upper), convert(lower))
            }
            JType::Array(component) => match self.convert(context, component) {
                Ty::Class(raw) => Ty::Class(array_of(&raw)),
                generic => Ty::GenericArray(Box::new(generic)),
            },
        }
    }

    pub fn field_ty(&self, owner: &str, field: &CompiledField) -> Ty {
        self.convert(&self.class_context(owner), &super::super::world::field_type(field))
    }

    pub fn parameter_tys(&self, owner: &str, method: &CompiledMethod) -> Vec<Ty> {
        let context = self.method_context(owner, method);
        super::super::world::method_types(method)
            .1
            .iter()
            .map(|ty| self.convert(&context, ty))
            .collect()
    }

    /// ArchUnit's `getSuperclass` with its type arguments. ArchUnit drops an interface's superclass, but takes the
    /// superclass of a `Signature` attribute as it is, so an interface with one has `Object`.
    pub fn superclass_ty(&self, class: &str) -> Option<Ty> {
        let read = self.class(class)?;
        let written = read
            .signature
            .as_deref()
            .and_then(super::super::signature::class)
            .and_then(|found| found.superclass);
        let raw = read
            .superclass
            .clone()
            .filter(|_| read.access & ACC_INTERFACE == 0)
            .map(|raw| JType::Class(raw, Vec::new()));
        written.or(raw).map(|ty| self.convert(&self.class_context(class), &ty))
    }

    /// ArchUnit's `getRawSuperclass`: see `superclass_ty`.
    pub fn raw_superclass(&self, class: &str) -> Option<String> {
        self.superclass_ty(class).map(|ty| self.erasure(&ty))
    }

    /// ArchUnit's `getSuperclass` and `getInterfaces`, with their type arguments.
    pub fn supertypes(&self, class: &str) -> (Option<Ty>, Vec<Ty>) {
        let context = self.class_context(class);
        (
            self.superclass_ty(class),
            self.generic_interfaces(class)
                .iter()
                .map(|ty| self.convert(&context, ty))
                .collect(),
        )
    }

    /// The type parameters of a class with their upper bounds.
    pub fn parameters_of(&self, class: &str) -> Vec<(String, Vec<Ty>)> {
        let context = self.class_context(class);
        let convert = |(name, bounds): Parameter| (name, bounds.iter().map(|ty| self.convert(&context, ty)).collect());
        self.type_parameters(class).into_iter().map(convert).collect()
    }

    fn variable_bounds(&self, variable: &str, declaration: &str) -> Vec<Ty> {
        if let Some((class, member)) = declaration.split_once('#') {
            let Some(method) = self.class(class).and_then(|found| {
                found
                    .methods
                    .iter()
                    .find(|method| format!("{}{}", method.name, method.descriptor) == member)
            }) else {
                return Vec::new();
            };
            let context = self.method_context(class, method);
            let own = super::super::world::method_types(method).0;
            return own
                .into_iter()
                .find(|(name, _)| name == variable)
                .map_or_else(Vec::new, |(_, bounds)| {
                    bounds.iter().map(|ty| self.convert(&context, ty)).collect()
                });
        }
        self.parameters_of(declaration)
            .into_iter()
            .find(|(name, _)| name == variable)
            .map_or_else(Vec::new, |(_, bounds)| bounds)
    }

    /// ArchUnit's `toErasure`.
    pub fn erasure(&self, ty: &Ty) -> String {
        self.erasure_at(ty, 0)
    }

    fn erasure_at(&self, ty: &Ty, depth: usize) -> String {
        let first = |types: &[Ty]| {
            types
                .first()
                .filter(|_| depth < DEPTH)
                .map_or_else(|| OBJECT.to_string(), |ty| self.erasure_at(ty, depth + 1))
        };
        match ty {
            Ty::Class(raw) | Ty::Parameterized(raw, _) => raw.clone(),
            Ty::Variable(variable, declaration) => first(&self.variable_bounds(variable, declaration)),
            Ty::Wildcard(upper, _) => first(upper),
            Ty::GenericArray(component) => array_of(&self.erasure_at(component, depth + 1)),
        }
    }
}

/// ArchUnit's simple name. A nested class has the name its `InnerClasses` entry gives: what follows its outer class
/// and `$`, without a local class's number (an anonymous class has none). Any other class has the part after the last
/// `.` and `$`, from its first identifier start on.
pub fn simple_name<'a>(classes: &Classes, name: &'a str) -> &'a str {
    let outer = classes
        .main
        .get(name)
        .filter(|class| class.nested.is_some())
        .and_then(|class| class.outer.as_deref());
    if let Some(rest) = outer
        .and_then(|outer| name.strip_prefix(outer))
        .and_then(|rest| rest.strip_prefix('$'))
    {
        return rest.trim_start_matches(|letter: char| letter.is_ascii_digit());
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    let last = last.rsplit('$').next().unwrap_or(last);
    last.find(|letter: char| letter.is_alphabetic() || letter == '_' || letter == '$')
        .map_or("", |at| &last[at..])
}
