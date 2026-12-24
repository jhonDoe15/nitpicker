//! What `@Transactional` says about a method called through its proxy: Spring's, Jakarta's and composed ones, on
//! the method, its class, a base class or an interface.
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ACC_STATIC, ClassFile, Method};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_FINAL, ACC_PRIVATE, ACC_PUBLIC, ClassIndex};
use crate::java::effects::flow::program::Program;
use crate::java::effects::scopes::TRANSACTIONAL;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Propagation {
    Required,
    Supports,
    Mandatory,
    RequiresNew,
    NotSupported,
    Never,
    Nested,
}

impl Propagation {
    pub fn parse(name: &str) -> Option<Propagation> {
        use Propagation::*;
        let all = [
            ("REQUIRED", Required),
            ("SUPPORTS", Supports),
            ("MANDATORY", Mandatory),
            ("REQUIRES_NEW", RequiresNew),
            ("NOT_SUPPORTED", NotSupported),
            ("NEVER", Never),
            ("NESTED", Nested),
        ];
        all.iter().find(|(known, _)| *known == name).map(|(_, value)| *value)
    }

    /// Whether the method takes part in a transaction that is already open.
    pub fn joins(self) -> bool {
        matches!(self, Propagation::Required | Propagation::Supports | Propagation::Mandatory)
    }

    /// Whether the method surely has a transaction while it runs.
    pub fn opens(self) -> bool {
        !matches!(self, Propagation::Supports | Propagation::NotSupported | Propagation::Never)
    }
}

pub struct Attribute {
    pub propagation: Propagation,
    pub manager: String,
    rollback: Vec<String>,
    keep: Vec<String>,
    rollback_names: Vec<String>,
    keep_names: Vec<String>,
}

impl Attribute {
    fn of(values: &[&Annotation]) -> Attribute {
        let value = |name: &'static str| values.iter().find_map(move |one| annotations::value(Some(*one), name));
        let texts = |names: &[&str]| -> Vec<String> {
            let mut found = Vec::new();
            for name in names {
                values.iter().for_each(|one| found.extend(annotations::strings(Some(*one), name)));
            }
            found
        };
        let constant = |element: Option<&Element>| match element {
            Some(Element::Enum(_, constant)) => Propagation::parse(constant),
            _ => None,
        };
        let propagation = constant(value("propagation")).or_else(|| constant(value("value")));
        let text = |element: Option<&Element>| match element {
            Some(Element::Text(text)) if !text.is_empty() => Some(text.to_string()),
            _ => None,
        };
        let manager = text(value("transactionManager")).or_else(|| text(value("value")));
        Attribute {
            propagation: propagation.unwrap_or(Propagation::Required),
            manager: manager.unwrap_or_default(),
            rollback: texts(&["rollbackFor", "rollbackOn"]),
            keep: texts(&["noRollbackFor", "dontRollbackOn"]),
            rollback_names: texts(&["rollbackForClassName"]),
            keep_names: texts(&["noRollbackForClassName"]),
        }
    }

    /// Whether an exception of this kind that leaves the method rolls the transaction back: the closest rule wins,
    /// and without one the unchecked ones do.
    pub fn rolls_back(&self, index: &ClassIndex, kind: &str, open: bool) -> bool {
        if open && self.keep.iter().any(|rule| rule != kind && index.is_subtype(rule, kind)) {
            return false;
        }
        let ancestors = index.ancestors(kind);
        let lineage = std::iter::once(kind.to_string()).chain(ancestors.order.iter().map(|name| name.to_string()));
        for name in lineage {
            let matches = |rules: &[String], patterns: &[String]| {
                rules.contains(&name) || patterns.iter().any(|part| name.replace('/', ".").contains(part.as_str()))
            };
            if matches(&self.keep, &self.keep_names) {
                return false;
            }
            if matches(&self.rollback, &self.rollback_names) {
                return true;
            }
        }
        unchecked(index, kind)
    }
}

pub fn unchecked(index: &ClassIndex, kind: &str) -> bool {
    index.is_subtype(kind, "java/lang/RuntimeException") || index.is_subtype(kind, "java/lang/Error")
}

/// The `@Transactional` written on an element, itself or through an annotation that carries it.
pub fn written<'a>(index: &ClassIndex, element: impl Iterator<Item = &'a Annotation>) -> Option<Attribute> {
    let element: Vec<&Annotation> = element.collect();
    let direct = element.iter().copied().find(|annotation| TRANSACTIONAL.contains(&&*annotation.desc));
    if let Some(found) = direct {
        return Some(Attribute::of(&[found]));
    }
    for own in element {
        let header = index.header(annotations::internal_name(&own.desc));
        let Some(class) = header.class() else { continue };
        if let Some(meta) = class.annotations().find(|meta| TRANSACTIONAL.contains(&&*meta.desc)) {
            return Some(Attribute::of(&[own, meta]));
        }
    }
    None
}

/// The annotation of a class, or of the nearest base class that has one.
fn on_class(index: &ClassIndex, class: &ClassFile) -> Option<Attribute> {
    if let Some(found) = written(index, class.annotations()) {
        return Some(found);
    }
    let mut next = class.super_name.clone();
    for _ in 0..12 {
        let header = index.library(&next?)?;
        let parent = header.class()?;
        if let Some(found) = written(index, parent.annotations()) {
            return Some(found);
        }
        next = parent.super_name.clone();
    }
    None
}

fn on_method(index: &ClassIndex, class: &ClassFile, method: &Method, inherited: bool) -> Option<Attribute> {
    let found = written(index, method.annotations());
    if found.is_some() || method.access & ACC_PUBLIC == 0 {
        return found;
    }
    match inherited {
        true => written(index, class.annotations()),
        false => on_class(index, class),
    }
}

/// What the proxy of an object of class `target` does when the method is called, `None` when it adds nothing.
pub fn attribute(program: &Program, target: &str, name: &str, desc: &str) -> Option<Attribute> {
    let index = &program.index;
    let (mut owner, mut at) = program.declaration(target, name, desc)?;
    // javac repeats a public method of a base class that is not public; the annotations are the base's.
    if owner.method(at).access & ACC_BRIDGE != 0
        && let Some(parent) = owner.class.super_name.clone()
        && let Some(found) = program.declaration(&parent, name, desc)
    {
        (owner, at) = found;
    }
    let method = owner.method(at);
    if method.access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0 || name.starts_with('<') {
        return None;
    }
    if let Some(found) = on_method(index, &owner.class, method, false) {
        return Some(found);
    }
    let ancestors = index.ancestors(&owner.class.name);
    for kind in &ancestors.order {
        let Some(header) = index.library(kind) else { continue };
        let Some(class) = header.class() else { continue };
        let same = class.methods.iter().find(|one| &*one.name == name && &*one.desc == desc);
        if let Some(found) = same.and_then(|one| on_method(index, class, one, true)) {
            return Some(found);
        }
    }
    None
}
