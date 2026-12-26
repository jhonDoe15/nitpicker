//! What `@Transactional` says about a method called through its proxy: Spring's, Jakarta's and composed ones, on
//! the method, its class, a base class or an interface. What depends on the Spring version is `Unclear` when the
//! class path does not show the version.
use super::library::Library;
use crate::behaviours::Answer;
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ACC_STATIC, ClassFile, Method};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_FINAL, ACC_PRIVATE, ACC_PUBLIC, ClassIndex};
use crate::java::effects::flow::program::Program;
use crate::java::effects::scopes::TRANSACTIONAL;
use std::rc::Rc;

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
        use Propagation::{Mandatory, Nested, Never, NotSupported, Required, RequiresNew, Supports};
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
        matches!(
            self,
            Propagation::Required | Propagation::Supports | Propagation::Mandatory
        )
    }

    /// Whether the method surely has a transaction while it runs.
    pub fn opens(self) -> bool {
        !matches!(
            self,
            Propagation::Supports | Propagation::NotSupported | Propagation::Never
        )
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
                for one in values {
                    found.extend(annotations::strings(Some(*one), name));
                }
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
        if open
            && self
                .keep
                .iter()
                .any(|rule| rule != kind && index.is_subtype(rule, kind))
        {
            return false;
        }
        let ancestors = index.ancestors(kind);
        let lineage = std::iter::once(kind.to_string()).chain(ancestors.order.iter().map(ToString::to_string));
        for name in lineage {
            let matches = |rules: &[String], patterns: &[String]| {
                rules.contains(&name)
                    || patterns
                        .iter()
                        .any(|part| name.replace('/', ".").contains(part.as_str()))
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

/// What the proxy of a bean adds to a call of a method.
#[derive(Clone)]
pub enum Proxy {
    Nothing,
    Transaction(Rc<Attribute>),
    /// There is an annotation, and whether Spring acts on it is not known.
    Unclear,
}

impl Proxy {
    fn or_else(self, next: impl FnOnce() -> Proxy) -> Proxy {
        if matches!(self, Proxy::Nothing) { next() } else { self }
    }

    pub fn attribute(&self) -> Option<&Attribute> {
        match self {
            Proxy::Transaction(attribute) => Some(attribute),
            _ => None,
        }
    }
}

struct Reader<'a> {
    index: &'a ClassIndex,
    library: &'a Library,
}

impl Reader<'_> {
    /// The `@Transactional` written on an element, itself or through an annotation that carries it.
    fn written<'e>(&self, element: impl Iterator<Item = &'e Annotation>) -> Proxy {
        let element: Vec<&Annotation> = element.collect();
        let known = |one: &&Annotation| TRANSACTIONAL.contains(&&*one.desc);
        let mut unclear = false;
        let mut read = |one: &Annotation| {
            let read = self.library.reads(&one.desc);
            unclear |= read == Answer::Unknown;
            read == Answer::Holds
        };
        if let Some(found) = element.iter().copied().filter(known).find(|one| read(one)) {
            return Proxy::Transaction(Rc::new(Attribute::of(&[found])));
        }
        for own in element.iter().filter(|one| !known(one)) {
            let header = self.index.header(annotations::internal_name(&own.desc));
            let Some(class) = header.class() else { continue };
            if let Some(meta) = class.annotations().filter(known).find(|one| read(one)) {
                return Proxy::Transaction(Rc::new(Attribute::of(&[*own, meta])));
            }
        }
        if unclear { Proxy::Unclear } else { Proxy::Nothing }
    }

    /// Whether an annotation of the class or of one of its methods is about transactions.
    fn any_written(&self, class: &ClassFile) -> bool {
        if let Some(known) = self.library.written.borrow().get(&*class.name) {
            return *known;
        }
        let nothing = |found: Proxy| matches!(found, Proxy::Nothing);
        let found = !nothing(self.written(class.annotations()))
            || class
                .methods
                .iter()
                .any(|method| !nothing(self.written(method.annotations())));
        self.library.written.borrow_mut().insert(class.name.to_string(), found);
        found
    }

    /// Whether the class, or one it extends or implements, has such an annotation.
    fn involved(&self, class: &str) -> bool {
        if let Some(known) = self.library.involved.borrow().get(class) {
            return *known;
        }
        let ancestors = self.index.ancestors(class);
        let mut lineage = std::iter::once(class).chain(ancestors.order.iter().map(|kind| &**kind));
        let found = lineage.any(|kind| {
            self.index
                .library(kind)
                .is_some_and(|header| header.class().is_some_and(|one| self.any_written(one)))
        });
        self.library.involved.borrow_mut().insert(class.to_string(), found);
        found
    }

    /// The annotation of a class, or of the nearest base class that has one.
    fn on_class(&self, class: &ClassFile) -> Proxy {
        let mut found = self.written(class.annotations());
        let mut next = class.super_name.clone();
        for _ in 0..12 {
            if !matches!(found, Proxy::Nothing) {
                break;
            }
            let Some(header) = next.take().and_then(|name| self.index.library(&name)) else {
                break;
            };
            let Some(parent) = header.class() else { break };
            found = self.written(parent.annotations());
            next = parent.super_name.clone();
        }
        found
    }

    fn on_method(&self, class: &ClassFile, method: &Method, inherited: bool) -> Proxy {
        let found = self.written(method.annotations());
        if method.access & ACC_PUBLIC == 0 {
            return match self.library.non_public {
                _ if matches!(found, Proxy::Nothing) => found,
                Answer::Holds => found,
                Answer::Differs => Proxy::Nothing,
                Answer::Unknown => Proxy::Unclear,
            };
        }
        found.or_else(|| {
            if inherited {
                self.written(class.annotations())
            } else {
                self.on_class(class)
            }
        })
    }
}

/// What the proxy of an object of class `target` does when the method is called.
pub fn proxy(program: &Program, library: &Library, target: &str, name: &str, desc: &str) -> Proxy {
    let index = &program.index;
    let reader = Reader { index, library };
    if !reader.involved(target) {
        return Proxy::Nothing;
    }
    let Some((mut owner, mut at)) = program.declaration(target, name, desc) else {
        return Proxy::Nothing;
    };
    // javac repeats a public method of a base class that is not public; the annotations are the base's.
    if owner.method(at).access & ACC_BRIDGE != 0
        && let Some(parent) = owner.class.super_name.clone()
        && let Some(found) = program.declaration(&parent, name, desc)
    {
        (owner, at) = found;
    }
    let method = owner.method(at);
    if method.access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0 || name.starts_with('<') {
        return Proxy::Nothing;
    }
    let mut found = reader.on_method(&owner.class, method, false);
    for kind in &index.ancestors(&owner.class.name).order {
        if !matches!(found, Proxy::Nothing) {
            break;
        }
        let Some(header) = index.library(kind) else { continue };
        let Some(class) = header.class() else { continue };
        if let Some(same) = class
            .methods
            .iter()
            .find(|one| &*one.name == name && &*one.desc == desc)
        {
            found = reader.on_method(class, same, true);
        }
    }
    found
}
