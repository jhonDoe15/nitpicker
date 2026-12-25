//! The injection points of a bean (`Lifetimes.componentInjections` and `injectedParameters`) and the bean types an
//! injected type asks for (`capturedTypes`).
use super::super::Classes;
use super::super::signature::{JType, Parameter};
use super::super::web::declared_methods;
use super::super::world::{self, ACC_SYNTHETIC};
use super::scope::Scopes;
use crate::java::types::compiled::{Annotation, CompiledClass, CompiledMethod, Value};

const LAZY: &str = "org.springframework.context.annotation.Lazy";
pub const INJECTION_MARKERS: [&str; 5] = [
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
    "jakarta.annotation.Resource",
    "javax.annotation.Resource",
];
const PROVIDERS: [&str; 4] = [
    "org.springframework.beans.factory.ObjectProvider",
    "org.springframework.beans.factory.ObjectFactory",
    "jakarta.inject.Provider",
    "javax.inject.Provider",
];
const CONTAINERS: [&str; 3] = ["java.util.Optional", "java.util.Collection", "java.util.Map"];
const OBJECT: &str = "java.lang.Object";

/// An injected type, with the class and the method type parameters its type variables are declared in.
pub struct Injected {
    kind: JType,
    owner: String,
    method: Vec<Parameter>,
}

/// `componentInjections`: the injected constructor's parameters, the injected fields that are not lazy, and the
/// parameters of injected methods.
pub fn component(scopes: &Scopes, owner: &str, class: &CompiledClass) -> Vec<Injected> {
    let mut found = Vec::new();
    if let Some(constructor) = injected_constructor(class) {
        found.extend(parameters(scopes, owner, constructor));
    }
    for field in &class.fields {
        if is_injection_point(&field.annotation_values) && !is_lazy(scopes, &field.annotation_values) {
            found.push(Injected {
                kind: world::field_type(field),
                owner: owner.to_string(),
                method: Vec::new(),
            });
        }
    }
    for method in declared_methods(class) {
        if is_injection_point(&method.annotation_values) {
            found.extend(parameters(scopes, owner, method));
        }
    }
    found
}

/// The only constructor javac did not generate as synthetic, else the first one marked for injection.
fn injected_constructor(class: &CompiledClass) -> Option<&CompiledMethod> {
    let is_declared = |method: &&CompiledMethod| method.name == "<init>" && method.access & ACC_SYNTHETIC == 0;
    let declared: Vec<&CompiledMethod> = class.methods.iter().filter(is_declared).collect();
    if declared.len() == 1 {
        return declared.first().copied();
    }
    declared
        .into_iter()
        .find(|constructor| is_injection_point(&constructor.annotation_values))
}

fn is_injection_point(annotations: &[Annotation]) -> bool {
    annotations
        .iter()
        .any(|annotation| INJECTION_MARKERS.contains(&annotation.name.as_str()))
}

/// `injectedParameters`: none when a lazy constructor or `void` method resolves them all lazily, else the
/// parameters that are not lazy themselves.
pub fn parameters(scopes: &Scopes, owner: &str, unit: &CompiledMethod) -> Vec<Injected> {
    let returns_void = unit.descriptor.ends_with(")V");
    if (unit.name == "<init>" || returns_void) && is_lazy(scopes, &unit.annotation_values) {
        return Vec::new();
    }
    let (method, arguments, _) = world::method_types(unit);
    arguments
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !is_lazy(scopes, &parameter_annotations(unit, *index)))
        .map(|(_, kind)| Injected {
            kind,
            owner: owner.to_string(),
            method: method.clone(),
        })
        .collect()
}

/// The annotations of one parameter, over the visible and invisible attributes, by the attribute's own index.
fn parameter_annotations(method: &CompiledMethod, index: usize) -> Vec<Annotation> {
    method
        .parameter_attributes
        .iter()
        .filter_map(|attribute| attribute.get(index))
        .flatten()
        .cloned()
        .collect()
}

/// `isLazy`: `@Lazy`, or an annotation carrying `@Lazy`, that is not `@Lazy(false)`.
fn is_lazy(scopes: &Scopes, annotations: &[Annotation]) -> bool {
    annotations.iter().any(|annotation| {
        let lazies: Vec<Annotation> = if annotation.name == LAZY {
            vec![annotation.clone()]
        } else {
            let carried = scopes
                .classes
                .class(&annotation.name)
                .map(|class| class.annotation_values.as_slice())
                .unwrap_or_default();
            carried.iter().filter(|meta| meta.name == LAZY).cloned().collect()
        };
        lazies
            .iter()
            .any(|lazy| scopes.get(lazy, "value") != Some(Value::Boolean(false)))
    })
}

/// `capturedTypes`: the class an injected type asks for; through the element type of an array and the last type
/// argument of an `Optional`, collection or map; nothing for a provider or a raw container.
pub fn captured_types(classes: &Classes, found: &Injected) -> Vec<String> {
    captured(classes, found, &found.kind, 0)
}

fn captured(classes: &Classes, found: &Injected, kind: &JType, depth: usize) -> Vec<String> {
    if depth > 32 {
        return Vec::new();
    }
    let raw = erasure(classes, found, kind, 0);
    if PROVIDERS.contains(&raw.as_str()) {
        return Vec::new();
    }
    if let Some(base) = raw.strip_prefix('[') {
        let base = descriptor_name(base.trim_start_matches('['));
        return captured(classes, found, &JType::Class(base, Vec::new()), depth + 1);
    }
    if !CONTAINERS.iter().any(|container| classes.assignable(&raw, container)) {
        return vec![raw];
    }
    match kind {
        JType::Class(_, arguments) if !arguments.is_empty() => {
            let last = arguments.last().map(unwildcard).unwrap_or_else(|| kind.clone());
            captured(classes, found, &last, depth + 1)
        }
        _ => Vec::new(),
    }
}

fn unwildcard(kind: &JType) -> JType {
    match kind {
        JType::Wildcard(upper, _) if !upper.is_empty() => upper[0].clone(),
        _ => kind.clone(),
    }
}

/// `toErasure().getName()`: an array as `[Lp.Name;`, a variable or wildcard as its first upper bound, else `Object`.
fn erasure(classes: &Classes, found: &Injected, kind: &JType, depth: usize) -> String {
    match kind {
        JType::Primitive(letter) => descriptor_name(&letter.to_string()),
        JType::Class(name, _) => name.clone(),
        JType::Array(component) => {
            let inner = if depth < 32 {
                erasure(classes, found, component, depth + 1)
            } else {
                OBJECT.to_string()
            };
            if inner.starts_with('[') {
                format!("[{inner}")
            } else if let Some(letter) = primitive_letter(&inner) {
                format!("[{letter}")
            } else {
                format!("[L{inner};")
            }
        }
        JType::Wildcard(upper, _) => upper
            .first()
            .filter(|_| depth < 32)
            .map_or_else(|| OBJECT.to_string(), |bound| erasure(classes, found, bound, depth + 1)),
        JType::Variable(name) => {
            let bounds = classes.bounds(&found.owner, &found.method, name);
            bounds
                .first()
                .filter(|_| depth < 32)
                .map_or_else(|| OBJECT.to_string(), |bound| erasure(classes, found, bound, depth + 1))
        }
    }
}

const PRIMITIVES: [(char, &str); 9] = [
    ('Z', "boolean"),
    ('B', "byte"),
    ('C', "char"),
    ('S', "short"),
    ('I', "int"),
    ('J', "long"),
    ('F', "float"),
    ('D', "double"),
    ('V', "void"),
];

fn primitive_letter(name: &str) -> Option<char> {
    PRIMITIVES
        .iter()
        .find(|(_, written)| *written == name)
        .map(|(letter, _)| *letter)
}

/// ArchUnit's class name for a field descriptor: `p.Outer$Inner`, `int`, `[Lp.Name;`, `[I`.
pub fn descriptor_name(descriptor: &str) -> String {
    if descriptor.starts_with('[') {
        return descriptor.replace('/', ".");
    }
    if let Some(name) = descriptor.strip_prefix('L').and_then(|rest| rest.strip_suffix(';')) {
        return name.replace('/', ".");
    }
    let letter = descriptor.chars().next().unwrap_or('V');
    PRIMITIVES
        .iter()
        .find(|(found, _)| *found == letter)
        .map_or_else(|| descriptor.to_string(), |(_, name)| name.to_string())
}
