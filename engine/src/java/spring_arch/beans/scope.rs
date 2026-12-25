//! `beans/BeanScope.java`: the lifetime of a bean from its `@Scope`, written on it or on an annotation it carries,
//! with the proxy mode that decides whether a short-lived bean reaches its users through a proxy.
//!
//! As in ArchUnit, an annotation's elements include the defaults its type declares (`@RequestScope` without
//! `proxyMode` proxies through `TARGET_CLASS`), when the type is on the class path.
use super::super::Classes;
use crate::java::bytecode::annotations::Element;
use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::types::compiled::{Annotation, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const SCOPE: &str = "org.springframework.context.annotation.Scope";
const PROXY_MODE: &str = "org.springframework.context.annotation.ScopedProxyMode";
const CONTAINER_SCOPES: [&str; 3] = ["", "singleton", "application"];
const SHORT_SCOPES: [&str; 5] = ["request", "session", "websocket", "step", "job"];
const PROXIES: [&str; 2] = ["TARGET_CLASS", "INTERFACES"];
pub const UNRESOLVED_PROXY: &str = "DEFAULT";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lifetime {
    Container,
    Prototype,
    Short,
    ShortProxied,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct BeanScope {
    pub name: String,
    pub lifetime: Lifetime,
}

impl BeanScope {
    pub fn is_singleton(&self) -> bool {
        self.lifetime == Lifetime::Container
    }
}

/// Annotation lookups with the element defaults of each annotation type, read once per type.
pub struct Scopes<'a> {
    pub classes: &'a Classes,
    defaults: RefCell<HashMap<String, Vec<(String, Value)>>>,
}

impl<'a> Scopes<'a> {
    pub fn new(classes: &'a Classes) -> Self {
        Scopes {
            classes,
            defaults: RefCell::default(),
        }
    }

    /// `JavaAnnotation.get`: the element as written, else its type's default.
    pub fn get(&self, annotation: &Annotation, element: &str) -> Option<Value> {
        self.properties(annotation)
            .into_iter()
            .find(|(name, _)| name == element)
            .map(|(_, value)| value)
    }

    /// `JavaAnnotation.getProperties`: the elements as written, then the defaults of the others.
    pub fn properties(&self, annotation: &Annotation) -> Vec<(String, Value)> {
        let mut found = annotation.elements.clone();
        for (name, value) in self.defaults_of(&annotation.name) {
            if !found.iter().any(|(written, _)| *written == name) {
                found.push((name, value));
            }
        }
        found
    }

    fn defaults_of(&self, annotation: &str) -> Vec<(String, Value)> {
        if let Some(known) = self.defaults.borrow().get(annotation) {
            return known.clone();
        }
        let bytes = self.classes.index.class_bytes(&annotation.replace('$', "."));
        let options = Options {
            skip_code: true,
            skip_debug: true,
            skip_frames: true,
        };
        let read = bytes
            .and_then(|bytes| ClassFile::read(&bytes, options).ok())
            .filter(|class| class.name.replace('/', ".") == annotation);
        let found: Vec<(String, Value)> = read
            .map(|class| {
                let declared = class.methods.iter();
                declared
                    .filter_map(|method| Some((method.name.to_string(), value_of(method.annotation_default.as_ref()?))))
                    .collect()
            })
            .unwrap_or_default();
        self.defaults.borrow_mut().insert(annotation.to_string(), found.clone());
        found
    }

    /// `BeanScope.of`: the scope of the first annotation that is `@Scope` or carries one, else singleton.
    pub fn of(&self, annotations: &[Annotation], default_proxy: &str) -> BeanScope {
        let singleton = BeanScope {
            name: "singleton".to_string(),
            lifetime: Lifetime::Container,
        };
        self.find(annotations, default_proxy, &mut HashSet::new())
            .unwrap_or(singleton)
    }

    fn find(
        &self,
        annotations: &[Annotation],
        default_proxy: &str,
        visited: &mut HashSet<String>,
    ) -> Option<BeanScope> {
        for annotation in annotations {
            if annotation.name == SCOPE {
                return Some(resolve(
                    &self.scope_name(annotation),
                    &proxy_mode(self.get(annotation, "proxyMode").as_ref(), default_proxy),
                ));
            }
            if !visited.insert(annotation.name.clone()) {
                continue;
            }
            let carried = self
                .classes
                .class(&annotation.name)
                .map(|class| class.annotation_values.clone())
                .unwrap_or_default();
            if let Some(meta) = self.find(&carried, default_proxy, visited) {
                let values = self.properties(annotation).into_iter().map(|(_, value)| value);
                let composed = values
                    .into_iter()
                    .find(|value| matches!(value, Value::Enum(kind, _) if kind == PROXY_MODE));
                return Some(match composed {
                    Some(mode) => resolve(&meta.name, &proxy_mode(Some(&mode), default_proxy)),
                    None => meta,
                });
            }
        }
        None
    }

    fn scope_name(&self, annotation: &Annotation) -> String {
        let text = |element: &str| match self.get(annotation, element) {
            Some(Value::Text(text)) => text,
            _ => String::new(),
        };
        let value = text("value");
        if value.is_empty() { text("scopeName") } else { value }
    }
}

/// `BeanScope.enumName`: the constant's name, `DEFAULT` for anything else.
pub fn enum_name(value: Option<&Value>) -> &str {
    match value {
        Some(Value::Enum(_, name)) => name,
        _ => UNRESOLVED_PROXY,
    }
}

fn proxy_mode(value: Option<&Value>, default_proxy: &str) -> String {
    let mode = enum_name(value);
    if mode == UNRESOLVED_PROXY { default_proxy } else { mode }.to_string()
}

fn resolve(name: &str, proxy_mode: &str) -> BeanScope {
    let lifetime = if CONTAINER_SCOPES.contains(&name) {
        Lifetime::Container
    } else if name == "prototype" {
        Lifetime::Prototype
    } else if !SHORT_SCOPES.contains(&name) || proxy_mode == UNRESOLVED_PROXY {
        Lifetime::Unknown
    } else if PROXIES.contains(&proxy_mode) {
        Lifetime::ShortProxied
    } else {
        Lifetime::Short
    };
    let name = if name.is_empty() { "singleton" } else { name };
    BeanScope {
        name: name.to_string(),
        lifetime,
    }
}

/// An `AnnotationDefault` value in the shape the class reader of `types::compiled` gives element values.
fn value_of(element: &Element) -> Value {
    let class_name = |descriptor: &str| {
        descriptor
            .strip_prefix('L')
            .and_then(|rest| rest.strip_suffix(';'))
            .unwrap_or(descriptor)
            .replace('/', ".")
    };
    match element {
        Element::Boolean(value) => Value::Boolean(*value),
        Element::Byte(value) => Value::Int(i64::from(*value)),
        Element::Char(value) => Value::Int(i64::from(*value)),
        Element::Short(value) => Value::Int(i64::from(*value)),
        Element::Int(value) => Value::Int(i64::from(*value)),
        Element::Long(value) => Value::Int(*value),
        Element::Float(value) => Value::Float(f64::from(*value)),
        Element::Double(value) => Value::Float(*value),
        Element::Text(text) => Value::Text(text.to_string()),
        Element::Class(descriptor) => Value::Class(class_name(descriptor)),
        Element::Enum(descriptor, name) => Value::Enum(class_name(descriptor), name.to_string()),
        Element::Annotation(nested) => Value::Annotation(Box::new(Annotation {
            name: class_name(&nested.desc),
            elements: nested
                .values
                .iter()
                .map(|(name, value)| (name.to_string(), value_of(value)))
                .collect(),
        })),
        Element::Array(values) => Value::Array(values.iter().map(value_of).collect()),
    }
}
