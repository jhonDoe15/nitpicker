//! What ArchUnit knows about any class the rules reach: the run's own classes, and the classes of the class path
//! read from their class files when a rule first asks (ArchUnit resolves them from its class path the same way).
//! A class the class path lacks has only its name, like ArchUnit's stub classes.
use super::Classes;
use super::signature::{self, JType, Parameter};
use crate::java::types::compiled::{self, Annotation, CompiledClass, CompiledField, CompiledMethod, Value};
use std::collections::HashSet;
use std::rc::Rc;

pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_SYNTHETIC: u16 = 0x1000;
pub const ACC_ANNOTATION: u16 = 0x2000;
const OBJECT: &str = "java.lang.Object";

impl Classes {
    /// A class of the run, else of the class path.
    pub fn class(&self, name: &str) -> Option<&CompiledClass> {
        if let Some(found) = self.main.get(name) {
            return Some(found);
        }
        let loaded = self
            .library
            .borrow()
            .get(name)
            .map(|class| class.as_deref().map(std::ptr::from_ref));
        let class = loaded.unwrap_or_else(|| self.load(name));
        // SAFETY: a loaded class is boxed, never replaced or removed, and so lives and stays put as long as `self`.
        class.map(|class| unsafe { &*class })
    }

    fn load(&self, name: &str) -> Option<*const CompiledClass> {
        let read = self
            .index
            .class_bytes(&name.replace('$', "."))
            .and_then(|bytes| compiled::parse(&bytes))
            .filter(|(read, _)| read == name);
        let mut library = self.library.borrow_mut();
        library
            .entry(name.to_string())
            .or_insert_with(|| read.map(|(_, class)| Box::new(class)))
            .as_deref()
            .map(std::ptr::from_ref)
    }

    pub fn annotated(&self, name: &str, annotation: &str) -> bool {
        self.class(name)
            .is_some_and(|class| class.annotations.iter().any(|found| found == annotation))
    }

    /// ArchUnit's `isMetaAnnotatedWith` for a class of the run or of the class path.
    pub fn meta_annotated(&self, name: &str, annotation: &str) -> bool {
        self.class(name)
            .is_some_and(|class| self.meta_in(&class.annotations, annotation))
    }

    /// Whether one of the annotations is the one asked for, or is (transitively) annotated with it.
    pub fn meta_in(&self, annotations: &[String], target: &str) -> bool {
        let mut seen = HashSet::new();
        annotations.iter().any(|name| self.meta_step(name, target, &mut seen))
    }

    fn meta_step(&self, name: &str, target: &str, seen: &mut HashSet<String>) -> bool {
        if name == target {
            return true;
        }
        if !seen.insert(name.to_string()) {
            return false;
        }
        self.class(name)
            .is_some_and(|class| class.annotations.iter().any(|next| self.meta_step(next, target, seen)))
    }

    /// ArchUnit's `isAssignableTo` by name: the class itself or one of its resolved supertypes.
    pub fn assignable(&self, name: &str, of: &str) -> bool {
        self.ancestors_of(name).contains(of)
    }

    fn ancestors_of(&self, name: &str) -> Rc<HashSet<String>> {
        if let Some(known) = self.ancestors.borrow().get(name) {
            return Rc::clone(known);
        }
        let mut pending = vec![name.to_string()];
        let mut seen = HashSet::new();
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(class) = self.class(&current) {
                pending.extend(class.superclass.iter().chain(&class.interfaces).cloned());
            }
        }
        let found = Rc::new(seen);
        self.ancestors.borrow_mut().insert(name.to_string(), Rc::clone(&found));
        found
    }

    /// The outermost class around a class of the run or of the class path.
    pub fn outermost(&self, name: &str) -> String {
        let mut current = name.to_string();
        let mut seen = HashSet::new();
        while let Some(outer) = self.class(&current).and_then(|found| found.outer.clone()) {
            if !seen.insert(current.clone()) {
                break;
            }
            current = outer;
        }
        current
    }

    /// The type parameters of a class with their bounds.
    pub fn type_parameters(&self, name: &str) -> Vec<Parameter> {
        self.class(name)
            .and_then(|class| class.signature.as_deref())
            .and_then(signature::class)
            .map_or_default(|found| found.parameters)
    }

    /// ArchUnit's `getSuperclass` with its type arguments; an interface has none.
    pub fn generic_superclass(&self, name: &str) -> Option<JType> {
        let class = self.class(name)?;
        if class.access & 0x0200 != 0 {
            return None;
        }
        let written = class
            .signature
            .as_deref()
            .and_then(signature::class)
            .and_then(|found| found.superclass);
        written.or_else(|| {
            class
                .superclass
                .as_ref()
                .map(|raw| JType::Class(raw.clone(), Vec::new()))
        })
    }

    /// ArchUnit's `getInterfaces` with their type arguments.
    pub fn generic_interfaces(&self, name: &str) -> Vec<JType> {
        let Some(class) = self.class(name) else {
            return Vec::new();
        };
        let written = class
            .signature
            .as_deref()
            .and_then(signature::class)
            .map(|found| found.interfaces);
        written
            .filter(|found| found.len() == class.interfaces.len())
            .unwrap_or_else(|| {
                class
                    .interfaces
                    .iter()
                    .map(|raw| JType::Class(raw.clone(), Vec::new()))
                    .collect()
            })
    }

    /// The upper bounds of a type variable a member of the class uses: the method's own, else the class's, else the
    /// classes around it. A variable no declaration names is bounded by `Object`.
    pub fn bounds(&self, class: &str, method: &[Parameter], variable: &str) -> Vec<JType> {
        if let Some((_, bounds)) = method.iter().find(|(name, _)| name == variable) {
            return bounds.clone();
        }
        let mut current = Some(class.to_string());
        let mut seen = HashSet::new();
        while let Some(name) = current.filter(|name| seen.insert(name.clone())) {
            if let Some((_, bounds)) = self
                .type_parameters(&name)
                .into_iter()
                .find(|(found, _)| found == variable)
            {
                return bounds;
            }
            current = self.class(&name).and_then(|found| found.outer.clone());
        }
        vec![JType::Class(OBJECT.to_string(), Vec::new())]
    }
}

/// A field's type with its type arguments.
pub fn field_type(field: &CompiledField) -> JType {
    field
        .signature
        .as_deref()
        .and_then(signature::field)
        .or_else(|| signature::field(&field.descriptor))
        .unwrap_or(JType::Primitive('V'))
}

/// A method's or constructor's own type parameters, parameter types and return type, generic where the signature
/// lists as many parameters as the descriptor (ArchUnit keeps the raw types otherwise).
pub fn method_types(method: &CompiledMethod) -> (Vec<Parameter>, Vec<JType>, JType) {
    let raw = signature::method(&method.descriptor);
    let written = method.signature.as_deref().and_then(signature::method);
    match (raw, written) {
        (Some(raw), Some(written)) if written.arguments.len() == raw.arguments.len() => {
            (written.parameters, written.arguments, written.returns)
        }
        (Some(raw), Some(written)) => (written.parameters, raw.arguments, written.returns),
        (Some(raw), None) => (Vec::new(), raw.arguments, raw.returns),
        (None, _) => (Vec::new(), Vec::new(), JType::Primitive('V')),
    }
}

/// ArchUnit's code units: methods, constructors and the static initializer.
pub fn code_units(class: &CompiledClass) -> impl Iterator<Item = &CompiledMethod> {
    class.methods.iter()
}

/// ArchUnit's `getMethods`: no constructor and no static initializer.
pub fn methods(class: &CompiledClass) -> impl Iterator<Item = &CompiledMethod> {
    class.methods.iter().filter(|method| !method.name.starts_with('<'))
}

/// Where a type is written: the class, and the type parameters of the method it is in.
pub struct Place<'a> {
    pub classes: &'a Classes,
    pub owner: &'a str,
    pub parameters: &'a [Parameter],
}

/// ArchUnit's `getAllInvolvedRawTypes`: the class of a type, its type arguments and bounds, and an array's base class.
pub fn involved(place: &Place, kind: &JType) -> Vec<String> {
    let mut into = Involved::default();
    involve(place, kind, &mut into);
    into.found
}

#[derive(Default)]
struct Involved {
    found: Vec<String>,
    seen: HashSet<String>,
}

fn involve(place: &Place, kind: &JType, into: &mut Involved) {
    match kind {
        JType::Class(name, arguments) => {
            into.found.push(name.clone());
            for argument in arguments {
                involve(place, argument, into);
            }
        }
        JType::Array(component) => involve(place, component, into),
        JType::Wildcard(upper, lower) => {
            for bound in upper.iter().chain(lower) {
                involve(place, bound, into);
            }
        }
        JType::Variable(name) if into.seen.insert(name.clone()) => {
            for bound in place.classes.bounds(place.owner, place.parameters, name) {
                involve(place, &bound, into);
            }
        }
        JType::Primitive(_) | JType::Variable(_) => {}
    }
}

/// The classes an annotation lists as its `value`.
pub fn listed_classes(annotation: &Annotation) -> impl Iterator<Item = &String> {
    let listed = annotation.elements.iter().find(|(name, _)| name == "value");
    let values = match listed {
        Some((_, Value::Array(values))) => values.as_slice(),
        _ => &[],
    };
    values.iter().filter_map(|value| match value {
        Value::Class(name) => Some(name),
        _ => None,
    })
}
