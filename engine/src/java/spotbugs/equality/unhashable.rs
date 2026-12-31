//! HE_USE_OF_UNHASHABLE_CLASS and HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS: a class of the run that declares
//! an `equals(Object)` of its own and keeps the `hashCode` of `Object` is put in a hashed collection, or is the first
//! type argument of one in the signature of a class, field or method.
//!
//! Measured on SpotBugs 4.9.8 (labs in `tests/fixtures/spotbugs/unhashable*`):
//! - each class is reported once per pattern, at the last place of the run: classes in SpotBugs' visiting order
//!   (`order.rs`), in a class its fields, then methods, then its own signature. So everything waits for the whole run.
//! - a signature counts with its first hashed collection only, type parameters first, then parameters, then the result.
//! - a call counts on a value SpotBugs sees as one of `HASHED` (priority 1) or as exactly `Map` or `Set` (2).
//!
//! An `IdentityHashMap` and a set made from one never call `hashCode`: outside `--spotbugs-exact` they do not count.
use super::super::classes::{Shape, lines};
use super::super::{Context, names, observed, place};
use super::hashcode;
use crate::engine::finding::Finding;
use crate::engine::source::{children, named_children, walk};
use crate::java::helpers::declarators;
use crate::java::spotbugs::order::{Rank, Visits};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use tree_sitter::Node;

pub const USE: &str = "HE_USE_OF_UNHASHABLE_CLASS";
pub const SIGNATURE: &str = "HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS";
pub const PATTERNS: &[&str] = &[USE, SIGNATURE];

const IDENTITY: &str = "java.util.IdentityHashMap";
const SETS: &[&str] = &["java.util.HashSet", "java.util.LinkedHashSet"];
const MAPS: &[&str] = &[
    "java.util.HashMap",
    "java.util.LinkedHashMap",
    "java.util.Hashtable",
    "java.util.WeakHashMap",
    "java.util.concurrent.ConcurrentHashMap",
    IDENTITY,
];

/// Where a use comes in its class: its fields, its methods, then its own signature; then its place in the source.
type Order = (u8, usize);

pub struct Use {
    /// The class that is hashed.
    hashed: String,
    /// The class whose signature or code holds the use.
    by: String,
    order: Order,
    pattern: &'static str,
    finding: Finding,
}

#[derive(Default)]
pub struct Noted {
    unhashable: HashSet<String>,
    uses: Vec<Use>,
}

/// The classes of the run that cannot be hashed, and every use that would hash one.
#[derive(Default)]
pub struct Unhashable(Mutex<Noted>);

impl Unhashable {
    /// Reports the last use of each unhashable class.
    pub fn settle(&self, visits: impl FnOnce() -> Visits, out: &mut Vec<Finding>) {
        let noted = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        let mut uses: Vec<Use> = noted
            .uses
            .into_iter()
            .filter(|found| noted.unhashable.contains(&found.hashed))
            .collect();
        if uses.is_empty() {
            return;
        }
        let visits = visits();
        let key =
            |found: &Use| -> (Option<Rank>, String, Order) { (visits.rank(&found.by), found.by.clone(), found.order) };
        uses.sort_by_cached_key(key);
        let last: HashMap<(String, &'static str), Finding> = uses
            .into_iter()
            .map(|found| ((found.hashed, found.pattern), found.finding))
            .collect();
        let mut last: Vec<Finding> = last.into_values().collect();
        last.sort_by(|one, two| (&one.file, one.line, &one.message).cmp(&(&two.file, two.line, &two.message)));
        out.append(&mut last);
    }
}

struct Notes<'c, 'a> {
    context: &'c Context<'a>,
    uses: Vec<Use>,
}

/// What is said about one use: where it is and what holds it.
struct Said {
    line: usize,
    order: Order,
    /// The class, field or method around, as the message names it.
    holder: String,
    place: String,
}

impl<'a> Notes<'_, 'a> {
    fn note(&mut self, pattern: &'static str, hashed: String, by: &str, at: Node, priority: u8, said: Said) {
        let binary = names::binary(self.context, &hashed);
        let used = if pattern == USE {
            "is used in a hashed data structure"
        } else {
            "it is used in a hashed context"
        };
        let message = format!(
            "{binary} doesn't define a hashCode() method but {used} in {}",
            said.holder
        );
        let arguments = vec![binary, said.holder];
        let found = self
            .context
            .finding_listed(pattern, at, said.line, message, said.place, arguments);
        self.uses.extend(found.map(|finding| Use {
            hashed,
            by: by.to_string(),
            order: said.order,
            pattern,
            finding: Finding {
                priority: Some(priority),
                ..finding
            },
        }));
    }

    /// The class of the run that is the key of the first hashed collection in the parts of a signature.
    fn hashed(&self, parts: &[Option<Node>]) -> Option<String> {
        let mut first = None;
        for part in parts.iter().flatten() {
            walk(*part, |node| {
                if first.is_none() && node.kind() == "generic_type" {
                    first = self.key(node);
                }
            });
        }
        let class = first?;
        self.context.resolver.index.from_source(&class).then_some(class)
    }

    /// The first type argument of a hashed collection, when it is a class without type arguments of its own.
    fn key(&self, generic: Node) -> Option<String> {
        let Type::Class(name, _) = self.context.resolver.type_node(generic)? else {
            return None;
        };
        if name == IDENTITY || !(SETS.contains(&name.as_str()) || MAPS.contains(&name.as_str())) {
            return None;
        }
        let arguments = children(generic)
            .into_iter()
            .find(|part| part.kind() == "type_arguments")?;
        let first = named_children(arguments)
            .into_iter()
            .find(|part| part.kind() != "line_comment" && part.kind() != "block_comment")?;
        if !matches!(first.kind(), "type_identifier" | "scoped_type_identifier") {
            return None;
        }
        match self.context.resolver.generic_type_node(first)? {
            Type::Class(class, _) => Some(class),
            _ => None,
        }
    }

    /// The key of the hashed collection an anonymous class made with `<>` extends.
    fn inferred(&self, class: Node) -> Option<String> {
        if class.kind() != "object_creation_expression"
            || !self.context.text(class.child_by_field_name("type")?).ends_with("<>")
        {
            return None;
        }
        let Type::Class(name, arguments) = self.context.resolver.type_of(class)? else {
            return None;
        };
        let hashes = SETS.contains(&name.as_str()) || (name != IDENTITY && MAPS.contains(&name.as_str()));
        match arguments.into_iter().next().filter(|_| hashes)? {
            Type::Class(key, inner) if inner.is_empty() && self.context.resolver.index.from_source(&key) => Some(key),
            _ => None,
        }
    }

    fn signatures(&mut self, shape: &Shape) {
        let context = self.context;
        let part = |node: Node<'_>, field: &str| node.child_by_field_name(field).map(|part| part.id());
        let binary = names::binary(context, &shape.own);
        let class = shape.class;
        let body = part(class, "body");
        let listed: Vec<Option<Node>> = match class.kind() {
            "object_creation_expression" => vec![class.child_by_field_name("type")],
            "enum_constant" => Vec::new(),
            _ => children(class)
                .into_iter()
                .filter(|child| {
                    Some(child.id()) != body
                        && matches!(
                            child.kind(),
                            "type_parameters" | "superclass" | "super_interfaces" | "extends_interfaces"
                        )
                })
                .map(Some)
                .collect(),
        };
        if let Some(hashed) = self.hashed(&listed).or_else(|| self.inferred(class)) {
            let said = Said {
                line: first_line(context, shape),
                order: (4, 0),
                holder: binary.clone(),
                place: place::class(context, &shape.own),
            };
            self.note(SIGNATURE, hashed, &shape.own, class, 1, said);
        }
        for member in &shape.members {
            match member.kind() {
                "field_declaration" | "constant_declaration" => self.field(shape, &binary, *member),
                "method_declaration" | "constructor_declaration" => self.method(shape, *member),
                _ => {}
            }
        }
        self.record(shape, &binary);
    }

    fn field(&mut self, shape: &Shape, binary: &str, member: Node) {
        let Some(hashed) = self.hashed(&[member.child_by_field_name("type")]) else {
            return;
        };
        for declarator in declarators(member) {
            let Some(name) = declarator.child_by_field_name("name") else {
                continue;
            };
            let name = self.context.text(name);
            let said = Said {
                line: 0,
                order: (1, declarator.start_byte()),
                holder: format!("{binary}.{name}"),
                place: place::member(self.context, &shape.own, name),
            };
            self.note(SIGNATURE, hashed.clone(), &shape.own, member, 1, said);
        }
    }

    fn method(&mut self, shape: &Shape, member: Node) {
        let parts = ["type_parameters", "parameters", "type"].map(|part| member.child_by_field_name(part));
        let Some(hashed) = self.hashed(&parts) else {
            return;
        };
        let constructor = member.kind() == "constructor_declaration";
        let line = if constructor {
            lines::constructor_start(self.context, member)
        } else {
            lines::method_start(self.context, member)
        };
        let label = names::method(self.context, &shape.own, member, None);
        let said = Said {
            line: line.unwrap_or(0),
            order: (2, member.start_byte()),
            place: place::function(&label),
            holder: label,
        };
        self.note(SIGNATURE, hashed, &shape.own, member, 1, said);
    }

    /// The fields of a record's components and the accessors javac writes for them, after every written method.
    fn record(&mut self, shape: &Shape, binary: &str) {
        if shape.class.kind() != "record_declaration" {
            return;
        }
        let components = shape
            .class
            .child_by_field_name("parameters")
            .map_or_default(named_children);
        let accessor = |name: &str| {
            shape.members.iter().any(|member| {
                let named = member
                    .child_by_field_name("name")
                    .is_some_and(|written| self.context.text(written) == name);
                let bare = member
                    .child_by_field_name("parameters")
                    .is_some_and(|list| list.named_child_count() == 0);
                member.kind() == "method_declaration" && named && bare
            })
        };
        let mut found = Vec::new();
        for component in components {
            let Some(name) = component.child_by_field_name("name") else {
                continue;
            };
            let name = self.context.text(name);
            if let Some(hashed) = self.hashed(&[component.child_by_field_name("type")]) {
                found.push((component, name, hashed, accessor(name)));
            }
        }
        for (component, name, hashed, written) in found {
            let label = format!("{binary}.{name}()");
            let said = Said {
                line: self.context.line(shape.class),
                order: (3, component.start_byte()),
                place: place::function(&label),
                holder: label,
            };
            if !written {
                self.note(SIGNATURE, hashed, &shape.own, component, 1, said);
            }
        }
    }

    fn call(&mut self, call: Node<'a>) -> Option<()> {
        let context = self.context;
        let object = call
            .child_by_field_name("object")
            .map(unwrap)
            .filter(|object| object.kind() != "super")?;
        let name = context.text(call.child_by_field_name("name")?);
        let arguments = named_children(call.child_by_field_name("arguments")?);
        let set = matches!((name, arguments.len()), ("add" | "contains" | "remove", 1));
        let map = matches!((name, arguments.len()), ("get" | "remove", 1) | ("put", 2));
        if !set && !map {
            return None;
        }
        let held = held(context, object);
        let receiver = seen(context, object, &held)?.erased().name();
        let priority = match receiver.as_str() {
            "java.util.Set" if set => 2,
            "java.util.Map" if map => 2,
            hashed if (set && SETS.contains(&hashed)) || (map && MAPS.contains(&hashed)) => 1,
            _ => return None,
        };
        if super::super::hardened() && (receiver == IDENTITY || by_identity(context, &held)) {
            return None;
        }
        let hashed = passed(context, unwrap(*arguments.first()?))?;
        if !context.resolver.index.from_source(&hashed) {
            return None;
        }
        let by = crate::java::types::scope::enclosing_types(context.resolver.scope, call)
            .into_iter()
            .next()?;
        let parameters = if name == "put" { "Object, Object" } else { "Object" };
        let called = format!("{receiver}.{name}({parameters})");
        let line = super::super::taint::lines::line(context, call);
        for holder in place::methods(context, call) {
            let said = Said {
                line,
                order: (2, call.start_byte()),
                holder,
                place: format!(
                    "{}|{}@{called}",
                    place::function(&called),
                    names::package_of(&names::binary(context, &by))
                ),
            };
            self.note(USE, hashed.clone(), &by, call, priority, said);
        }
        Some(())
    }
}

/// The class SpotBugs sees a value as: without the cast javac leaves out where the called method takes an `Object`.
fn passed<'a>(context: &Context<'a>, value: Node<'a>) -> Option<String> {
    if value.kind() == "method_invocation" {
        let found = context.resolver.resolve_call(value)?;
        return Some(found.method.returns.erased().name());
    }
    let seen = seen(context, value, &held(context, value)).or_else(|| {
        let written = context.resolver.type_of(value)?;
        let name = context.text(value);
        let generic = value.kind() == "identifier" && observed::generic_parameter(context, value, name);
        match written {
            Type::Variable(name) => context.resolver.upper_bounds(value, &name)?.first().cloned(),
            other => generic.then_some(other),
        }
    });
    match seen? {
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

/// The type SpotBugs sees a value with. It knows the class of an anonymous object, which is no class these patterns
/// name, except in a local declared with type arguments: there it takes the declared type.
fn seen<'a>(context: &Context<'a>, value: Node<'a>, held: &[Node<'a>]) -> Option<Type> {
    if !held.iter().copied().any(anonymous) {
        return observed::observed(context, value);
    }
    let local = value.kind() == "identifier" && super::super::fields::field_key(context, value).is_none();
    let declared = context.resolver.type_of(value).filter(|_| local)?;
    matches!(&declared, Type::Class(_, arguments) if !arguments.is_empty()).then_some(declared)
}

/// The value itself, or every value the local or field may hold.
fn held<'a>(context: &Context<'a>, object: Node<'a>) -> Vec<Node<'a>> {
    let stored = match super::super::fields::field_key(context, object) {
        Some(key) => observed::field_stores(context).get(&key).cloned().unwrap_or_default(),
        None if object.kind() == "identifier" => observed::local_values(context, object, context.text(object)),
        None => Vec::new(),
    };
    if stored.is_empty() { vec![object] } else { stored }
}

fn anonymous(value: Node) -> bool {
    let value = unwrap(value);
    value.kind() == "object_creation_expression" && children(value).iter().any(|part| part.kind() == "class_body")
}

/// Whether the collection is one that was made from an `IdentityHashMap`.
fn by_identity(context: &Context, held: &[Node]) -> bool {
    held.iter().all(|value| {
        let mut found = false;
        crate::engine::source::walk(*value, |part| {
            found |= part.kind() == "object_creation_expression"
                && context
                    .resolver
                    .type_of(part)
                    .is_some_and(|kind| kind.erased().name() == IDENTITY);
        });
        found
    })
}

/// The line SpotBugs gives a class: that of its first instruction, or the body of an anonymous class; none for a
/// class without code.
fn first_line(context: &Context, shape: &Shape) -> usize {
    let body = children(shape.class)
        .into_iter()
        .find(|part| part.kind() == "class_body" && shape.class.kind() == "object_creation_expression");
    shape
        .first_line
        .or_else(|| body.map(|body| context.line(body)))
        .unwrap_or(0)
}

/// Notes a class of the file: whether it cannot be hashed, and what its signatures hash.
pub fn declared(context: &Context, shape: &Shape) {
    let mut notes = Notes {
        context,
        uses: Vec::new(),
    };
    if context.wants(&[SIGNATURE]) {
        notes.signatures(shape);
    }
    let mut noted = context.hashing.borrow_mut();
    noted.uses.append(&mut notes.uses);
    if hashcode::unhashable(context, shape) {
        noted.unhashable.insert(shape.own.clone());
    }
}

/// Hands over what the file's classes noted, and every call that hashes a class of the run.
pub fn gather(context: &Context, all: &Unhashable) {
    let mut notes = Notes {
        context,
        uses: Vec::new(),
    };
    if context.wants(&[USE]) {
        walk(context.file.tree.root_node(), |node| {
            if node.kind() == "method_invocation" {
                notes.call(node);
            }
        });
    }
    let noted = context.hashing.take();
    let mut all = all.0.lock().unwrap_or_else(PoisonError::into_inner);
    all.unhashable.extend(noted.unhashable);
    all.uses.extend(noted.uses);
    all.uses.append(&mut notes.uses);
}
