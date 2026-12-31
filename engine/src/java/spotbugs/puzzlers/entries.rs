//! DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS: what a map's `entrySet()` returns, directly or through a local that holds
//! nothing else, handed to an `addAll(Collection)` or to the constructor of a `Set` of the JDK, which keeps entry
//! objects the map may use again. SpotBugs goes by the class the map is declared as: `IdentityHashMap` and `EnumMap`
//! are priority 1, `Map` itself is 2 and the others are 3, which is not reported. Once per method and line.
use super::super::dumb::found::Found;
use super::super::dumb::numbers::source::{Source, placed};
use super::super::dumb::numbers::values::{operator, stores};
use super::super::idioms::called;
use super::super::observed::{BODIES, always_before};
use super::super::taint::lines::after;
use super::super::{Context, names, place};
use super::{Method, side};
use crate::engine::source::{ancestor, walk};
use crate::java::helpers::arguments;
use crate::java::types::expr::{Binding, Call, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS";
const COPIES: usize = 6;
const COLLECTION: &str = "java.util.Collection";
const SETS: &[&str] = &[
    "java.util.HashSet",
    "java.util.LinkedHashSet",
    "java.util.TreeSet",
    "java.util.concurrent.CopyOnWriteArraySet",
    "java.util.concurrent.ConcurrentSkipListSet",
];

/// The call and the class of its receiver, erased.
fn receiver(call: &Call) -> String {
    call.receiver.erased().name()
}

/// What the call or creation keeps the elements of, and how SpotBugs names the method.
fn keeper<'a>(context: &Context, node: Node<'a>) -> Option<(Node<'a>, String)> {
    let [given] = arguments(node)[..] else { return None };
    let collection = Type::Class(COLLECTION.to_string(), Vec::new());
    if node.kind() == "object_creation_expression" {
        let class = context.resolver.type_of(node)?.erased().name();
        let body = node.child_by_field_name("body").is_some()
            || crate::engine::source::children(node)
                .iter()
                .any(|part| part.kind() == "class_body");
        return (SETS.contains(&class.as_str()) && !body)
            .then(|| (given, called(context, &class, "<init>", &[collection])));
    }
    let named = node.kind() == "method_invocation" && context.text(node.child_by_field_name("name")?) == "addAll";
    let call = named.then(|| context.resolver.resolve_call(node)).flatten()?;
    let takes = !call.method.is_static && matches!(&call.method.parameters[..], [only] if only.name() == COLLECTION);
    takes.then(|| (given, called(context, &receiver(&call), "addAll", &[collection])))
}

/// Whether the stores that reach a use of a local are all it can hold there.
fn covered<'a>(context: &Context, usage: Node<'a>, stores: &[Node<'a>]) -> bool {
    let Some(body) = ancestor(usage, BODIES) else {
        return false;
    };
    let name = context.text(usage);
    let mut declared = false;
    walk(body, |node| {
        declared |= node.kind() == "variable_declarator"
            && node.end_byte() <= usage.start_byte()
            && node
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name);
    });
    declared || stores.iter().any(|store| always_before(*store, usage, body))
}

/// The `entrySet()` calls a value comes from, when it comes from nothing else, and the local it was first held in.
fn origins<'a>(context: &Context, value: Node<'a>, depth: usize) -> Option<(Vec<Node<'a>>, Option<String>)> {
    let value = unwrap(value);
    if depth > COPIES {
        return None;
    }
    match value.kind() {
        "method_invocation" => {
            let named = context.text(value.child_by_field_name("name")?) == "entrySet";
            named.then(|| (vec![value], None))
        }
        "cast_expression" => origins(context, side(value, "value")?, depth + 1),
        "ternary_expression" => {
            let (mut calls, held) = origins(context, side(value, "consequence")?, depth + 1)?;
            let (others, other) = origins(context, side(value, "alternative")?, depth + 1)?;
            calls.extend(others);
            Some((calls, other.or(held)))
        }
        "assignment_expression" if operator(context, value) == "=" => {
            origins(context, side(value, "right")?, depth + 1)
        }
        "identifier" => {
            let name = context.text(value);
            if !matches!(context.resolver.binding(value, name), Some(Binding::Local(_))) {
                return None;
            }
            let stores = stores(context, value, name);
            if stores.is_empty() || !covered(context, value, &stores) {
                return None;
            }
            let mut calls = Vec::new();
            let mut held = Some(name.to_string());
            for store in stores {
                let given = match store.kind() {
                    "variable_declarator" => side(store, "value")?,
                    "assignment_expression" if operator(context, store) == "=" => side(store, "right")?,
                    _ => return None,
                };
                let (from, first) = origins(context, given, depth + 1)?;
                calls.extend(from);
                held = first.or(held);
            }
            Some((calls, held))
        }
        _ => None,
    }
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let (given, keeper) = keeper(context, node)?;
    let (calls, held) = origins(context, given, 0)?;
    let owners: Vec<(Node, Call)> = calls
        .into_iter()
        .map(|call| Some((call, context.resolver.resolve_call(call)?)))
        .collect::<Option<_>>()?;
    let (first, call) = owners.first()?;
    let owner = receiver(call);
    if owners.iter().any(|(_, other)| receiver(other) != owner) {
        return None;
    }
    let priority = match owner.as_str() {
        "java.util.IdentityHashMap" | "java.util.EnumMap" => 1,
        "java.util.Map" => 2,
        _ => return None,
    };
    let label = method.label;
    let map = names::short(&names::binary(context, &owner)).to_string();
    let message = format!("Adding elements of an entry set may fail due to reuse of {map}.Entry object in {label}");
    let place = match held {
        Some(name) => place::variable(&keeper, &name),
        None => placed(
            context,
            *first,
            label,
            &Source::Call(called(context, &owner, "entrySet", &call.method.parameters)),
        ),
    };
    let line = if node.kind() == "method_invocation" {
        context.line(node.child_by_field_name("arguments")?)
    } else {
        after(context, node)
    };
    Some(Found {
        line,
        place: Some(place),
        arguments: vec![map, label.to_string()],
        ..method.found(PATTERN, node, priority, message)
    })
}
