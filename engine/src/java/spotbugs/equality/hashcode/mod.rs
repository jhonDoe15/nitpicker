//! The hashCode patterns: HE_EQUALS_USE_HASHCODE (a class declares `equals` and gets `hashCode` from `Object`),
//! HE_EQUALS_NO_HASHCODE (it declares `equals(Object)` and inherits `hashCode` from a superclass) and
//! HE_INHERITS_EQUALS_USE_HASHCODE (a concrete class inherits `equals` from an abstract class and `hashCode` from
//! `Object`).
pub mod falsy;
pub mod trivial;

use super::super::classes::{Shape, lines};
use super::super::{Context, lombok, names, place};
use super::equals::{methods, takes};
use crate::engine::source::children;
use crate::java::helpers::has_modifier;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Method, OBJECT, Type, flag};
use crate::java::types::scope::TYPE_DECLARATIONS;
use std::collections::HashSet;
use tree_sitter::Node;
use trivial::trivial;

pub const PATTERNS: &[&str] = &[
    "HE_EQUALS_USE_HASHCODE",
    "HE_EQUALS_NO_HASHCODE",
    "HE_INHERITS_EQUALS_USE_HASHCODE",
];

/// Where a class gets `hashCode()` from.
enum Hash<'i> {
    Object,
    Declared(&'i ClassInfo),
    /// A superclass SpotBugs cannot load: it takes `hashCode()` as declared there.
    Hidden,
}

/// What the superclass chain of a class holds, nearest first.
struct Above<'i> {
    hash: Hash<'i>,
    /// The class that declares `equals(Object)`, below any `hashCode()`.
    equals: Option<&'i ClassInfo>,
}

fn declares_hash(info: &ClassInfo) -> bool {
    info.methods
        .iter()
        .any(|method| method.name == "hashCode" && method.parameters.is_empty() && !method.is_static)
}

fn declares_equals(info: &ClassInfo) -> bool {
    info.methods
        .iter()
        .any(|method| method.name == "equals" && !method.is_static && takes(&method.parameters, OBJECT))
}

/// The chain as SpotBugs sees the class path: a hidden class ends it; `None` when a class is not known at all or
/// the chain loops. A public class holds the bridges javac writes into it.
fn above<'i>(index: &'i TypeIndex, own: &str) -> Option<Above<'i>> {
    let mut found = Above {
        hash: Hash::Object,
        equals: None,
    };
    let mut seen = HashSet::from([own.to_string()]);
    let mut next = index.get(own)?.superclass.clone();
    while let Some(name) = next.filter(|name| name != OBJECT) {
        if !seen.insert(name.clone()) {
            return None;
        }
        let Some(info) = index.get_seen(&name) else {
            index.get(&name)?;
            return Some(Above {
                hash: Hash::Hidden,
                ..found
            });
        };
        let public = info.flags & flag::PUBLIC != 0;
        if declares_hash(info) || (public && bridges(index, info.superclass.clone(), Method::is_hash_code)) {
            return Some(Above {
                hash: Hash::Declared(info),
                ..found
            });
        }
        if found.equals.is_none()
            && (declares_equals(info) || (public && bridges(index, info.superclass.clone(), is_equals)))
        {
            found.equals = Some(info);
        }
        next = info.superclass.clone();
    }
    Some(found)
}

fn is_equals(method: &Method) -> bool {
    method.name == "equals" && takes(&method.parameters, OBJECT)
}

/// Whether javac writes a bridge for a method into a public class whose superclass is `first`: the nearest class
/// above that declares it is not public, nor is any class on the way, and it declares the method public or
/// protected, and neither `final` nor abstract.
fn bridges(index: &TypeIndex, first: Option<String>, wanted: fn(&Method) -> bool) -> bool {
    let mut seen = HashSet::new();
    let mut next = first;
    while let Some(name) = next.filter(|name| name != OBJECT && seen.insert(name.clone())) {
        let Some(info) = index.get(&name).filter(|info| info.flags & flag::PUBLIC == 0) else {
            return false;
        };
        if let Some(method) = info.methods.iter().find(|method| !method.is_static && wanted(method)) {
            return method.detail.access & 5 != 0 && method.detail.access & 0x10 == 0 && !method.is_abstract;
        }
        next = info.superclass.clone();
    }
    false
}

fn plain(shape: &Shape) -> bool {
    matches!(shape.class.kind(), "class_declaration" | "object_creation_expression")
}

fn member(shape: &Shape) -> bool {
    shape.class.kind() == "class_declaration" && shape.class.parent().is_some_and(|parent| parent.kind() != "block")
}

fn in_interface(shape: &Shape) -> bool {
    let holder = shape
        .class
        .parent()
        .and_then(|body| body.parent())
        .filter(|holder| TYPE_DECLARATIONS.contains(&holder.kind()));
    holder.is_some_and(|holder| matches!(holder.kind(), "interface_declaration" | "annotation_type_declaration"))
}

/// Whether javac marks the class file public: a public or protected class that is not local, or a class declared
/// in an interface.
fn public(shape: &Shape) -> bool {
    member(shape)
        && (in_interface(shape) || has_modifier(shape.class, "public") || has_modifier(shape.class, "protected"))
}

/// Whether the source declares the class public, which is what makes javac write bridges into it.
fn declared_public(shape: &Shape) -> bool {
    member(shape) && (in_interface(shape) || has_modifier(shape.class, "public"))
}

fn instance_field(shape: &Shape) -> bool {
    let instance = |member: &Node| !has_modifier(*member, "static") && !has_modifier(*member, "transient");
    shape
        .members
        .iter()
        .any(|member| member.kind() == "field_declaration" && instance(member))
}

fn own_hash(context: &Context, shape: &Shape) -> bool {
    let written =
        lombok::written(context, &shape.own).any(|method| method.name == "hashCode" && method.descriptor == "()I");
    let declared = methods(context, shape, "hashCode")
        .iter()
        .any(|(_, parameters)| parameters.is_empty());
    written || declared || bridged(context, shape, Method::is_hash_code)
}

/// An `equals` the class declares: its first line, its place and whether its body is trivial.
struct Declared {
    line: Option<usize>,
    label: String,
    trivial: bool,
}

fn declared(context: &Context, shape: &Shape, method: Node) -> Declared {
    let first = method
        .child_by_field_name("parameters")
        .and_then(|list| list.named_child(0));
    let name = first
        .and_then(|first| first.child_by_field_name("name"))
        .map_or("", |name| context.text(name));
    let trivial = method
        .child_by_field_name("body")
        .is_some_and(|body| trivial(context, body, name));
    Declared {
        line: lines::method_start(context, method),
        label: names::method(context, &shape.own, method, None),
        trivial,
    }
}

fn bridged(context: &Context, shape: &Shape, wanted: fn(&Method) -> bool) -> bool {
    let index = context.resolver.index;
    declared_public(shape)
        && bridges(
            index,
            index.get(&shape.own).and_then(|info| info.superclass.clone()),
            wanted,
        )
}

/// The bridge `equals(Object)`, placed on the first line of the class declaration.
fn bridge(context: &Context, shape: &Shape) -> Option<Declared> {
    let label = format!("{}.equals(Object)", names::binary(context, &shape.own));
    bridged(context, shape, is_equals).then(|| Declared {
        line: Some(context.line(shape.class)),
        label,
        trivial: false,
    })
}

fn report(context: &Context, shape: &Shape, pattern: &'static str, method: &Declared, priority: u8, text: &str) {
    let binary = names::binary(context, &shape.own);
    let Some(line) = method.line else { return };
    context.report_listed(
        pattern,
        shape.class,
        line,
        format!("{binary} {text}"),
        place::function(&method.label),
        priority,
        vec![binary],
    );
}

fn defined(context: &Context, shape: &Shape, object: Option<Declared>, selfs: Option<Declared>) {
    let Some(found) = above(context.resolver.index, &shape.own) else {
        return;
    };
    let abstract_class = has_modifier(shape.class, "abstract");
    match (found.hash, object) {
        (Hash::Object, Some(method)) => {
            let priority = 1 + u8::from(abstract_class) + u8::from(!public(shape)) + 2 * u8::from(method.trivial);
            if priority <= 2 {
                report(
                    context,
                    shape,
                    "HE_EQUALS_USE_HASHCODE",
                    &method,
                    priority,
                    "defines equals and uses Object.hashCode()",
                );
            }
        }
        (Hash::Object, None) => {
            if let (Some(method), true) = (selfs, public(shape)) {
                report(
                    context,
                    shape,
                    "HE_EQUALS_USE_HASHCODE",
                    &method,
                    2,
                    "defines equals and uses Object.hashCode()",
                );
            }
        }
        (hash, Some(method)) => {
            let fixed = |method: &Method| {
                method.name == "hashCode" && method.parameters.is_empty() && method.detail.access & 0x10 != 0
            };
            let skipped = match hash {
                Hash::Declared(holder) => {
                    holder.methods.iter().any(fixed)
                        || names::binary(context, &holder.name).starts_with("java.util.Abstract")
                }
                _ => false,
            };
            if !skipped && !abstract_class && instance_field(shape) && !method.trivial {
                report(
                    context,
                    shape,
                    "HE_EQUALS_NO_HASHCODE",
                    &method,
                    2,
                    "defines equals but not hashCode",
                );
            }
        }
        (_, None) => {}
    }
}

fn inherited(context: &Context, shape: &Shape) {
    let Some(found) = above(context.resolver.index, &shape.own) else {
        return;
    };
    let Some(holder) = found
        .equals
        .filter(|holder| holder.flags & flag::ABSTRACT != 0 && matches!(found.hash, Hash::Object))
    else {
        return;
    };
    let anonymous = shape.class.kind() == "object_creation_expression";
    let body = children(shape.class)
        .into_iter()
        .find(|part| anonymous && part.kind() == "class_body");
    let Some(line) = body
        .map(|body| context.line(body))
        .or(shape.first_line)
        .filter(|_| !holder.is_interface)
    else {
        return;
    };
    let binary = names::binary(context, &shape.own);
    let message = format!("{binary} inherits equals and uses Object.hashCode()");
    context.report_listed(
        "HE_INHERITS_EQUALS_USE_HASHCODE",
        shape.class,
        line,
        message,
        place::class(context, &shape.own),
        2,
        vec![binary],
    );
}

/// Whether objects of the class are equal by an `equals(Object)` it writes and hashed by `Object`: not for an abstract
/// class or an `equals` that does what that of `Object` does.
pub fn unhashable(context: &Context, shape: &Shape) -> bool {
    if !plain(shape) || has_modifier(shape.class, "abstract") || own_hash(context, shape) {
        return false;
    }
    methods(context, shape, "equals")
        .iter()
        .any(|(method, parameters)| takes(parameters, OBJECT) && !declared(context, shape, *method).trivial)
        && above(context.resolver.index, &shape.own).is_some_and(|found| matches!(found.hash, Hash::Object))
}

/// The priority of an `equals` of the class's own type where `equals(Object)` is that of `Object`: surer in a public
/// class, and in a concrete one with a `hashCode` other than that of `Object`; `None` when it is hidden.
pub fn self_equals_priority(context: &Context, shape: &Shape) -> Option<u8> {
    let hashes = own_hash(context, shape)
        || above(context.resolver.index, &shape.own).is_some_and(|found| !matches!(found.hash, Hash::Object));
    let surer = u8::from(hashes && !has_modifier(shape.class, "abstract"));
    Some(2 + u8::from(!public(shape)) - surer).filter(|priority| *priority <= 2)
}

pub fn check(context: &Context, shape: &Shape) {
    let written = lombok::written(context, &shape.own).any(|method| method.name == "equals");
    if !plain(shape) || written || own_hash(context, shape) {
        return;
    }
    let concrete = |method: &Node| !has_modifier(*method, "abstract");
    let equals = methods(context, shape, "equals");
    let object = equals
        .iter()
        .find(|(method, parameters)| concrete(method) && takes(parameters, OBJECT));
    let object = object
        .map(|(method, _)| declared(context, shape, *method))
        .or_else(|| bridge(context, shape));
    let own = |(method, parameters): &&(Node, Vec<Type>)| {
        concrete(method) && has_modifier(*method, "public") && takes(parameters, &shape.own)
    };
    let selfs = equals
        .iter()
        .find(own)
        .map(|(method, _)| declared(context, shape, *method));
    if object.is_some() || selfs.is_some() {
        defined(context, shape, object, selfs);
    } else if !has_modifier(shape.class, "abstract") {
        inherited(context, shape);
    }
}
