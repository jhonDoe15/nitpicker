//! When an inherited `equals(Object)` is identity by design, so fields a subclass adds stay out of it on purpose
//! (#4044): `equality::equals` asks this before it reports EQ_DOESNT_OVERRIDE_EQUALS outside `--spotbugs-exact`.
//! Only the source of the class that declares `equals` is evidence, read closed: every field the body reads must
//! be one of the declaring class's own (directly, or through a getter of the class that only returns it), and
//! every other call must resolve to a JDK comparison: `equals(Object)` on a value other than `this` or `super`,
//! `Object.getClass`, `Class.isAssignableFrom`, `Objects.equals` or `deepEquals`, `Arrays.equals` or
//! `deepEquals`, or a boxed type's static `compare`. A project method of one of those names, anything else, or a
//! class read only from a class file keeps the finding. Two shapes then count. A persistent class (`@Entity`,
//! `@MappedSuperclass`, `@Embeddable`) inheriting an `equals` that a mapped class declares and that compares only
//! `@Id` or `@EmbeddedId` fields: entity identity is the primary key. And an `equals` that tests `getClass()` of
//! the receiver against the argument's and leaves out of its own instance fields (not `transient`) at least one that
//! holds state of its own: it is defined by a key. A field left out holds state when the class writes it from a
//! parameter of the writing method that no other field takes, and no compared field is computed from that
//! parameter or from the field itself; one written inside `hashCode()` or `toString()` is a cache, and one written
//! only from the class's other fields is derived, neither of which counts. Any other field left out, one never
//! written in the class among them, keeps the finding. Neither shape applies when the reported class, or one
//! between it and the declaring class, declares a `hashCode()` of its own.
use super::super::Context;
use super::equals::takes;
use crate::engine::source::{named_children, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{ClassInfo, OBJECT, flag};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const PERSISTENCE: [&str; 2] = ["javax.persistence.", "jakarta.persistence."];
const PERSISTENT: &[&str] = &["Entity", "MappedSuperclass", "Embeddable"];
const MAPPED: &[&str] = &["Entity", "MappedSuperclass"];
const KEYS: &[&str] = &["Id", "EmbeddedId"];
/// The JDK methods an `equals` calls to compare what it read, which read no state of the class: declaring class
/// and name, as the call resolves.
const COMPARING: &[(&str, &str)] = &[
    ("java.lang.Object", "getClass"),
    ("java.lang.Class", "isAssignableFrom"),
    ("java.util.Objects", "equals"),
    ("java.util.Objects", "deepEquals"),
    ("java.util.Arrays", "equals"),
    ("java.util.Arrays", "deepEquals"),
    ("java.lang.Boolean", "compare"),
    ("java.lang.Byte", "compare"),
    ("java.lang.Character", "compare"),
    ("java.lang.Short", "compare"),
    ("java.lang.Integer", "compare"),
    ("java.lang.Long", "compare"),
    ("java.lang.Float", "compare"),
    ("java.lang.Double", "compare"),
];

fn persistence(names: &[String], kinds: &[&str]) -> bool {
    let kind = |name: &String| PERSISTENCE.iter().filter_map(|prefix| name.strip_prefix(prefix)).any(|rest| kinds.contains(&rest));
    names.iter().any(kind)
}

/// What the class's own writes to an instance field show it holds.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    /// A value of its own: written from a parameter no other field takes.
    State,
    /// A cache: written inside `hashCode()` or `toString()`.
    Cache,
    /// A value computed only from the class's other fields.
    Derived,
    /// Nothing the class's code shows: never written in it, or written from something else.
    Unknown,
}

/// What an `equals` body reads, when every part of it is accounted for.
struct Reading {
    /// The declaring class's own fields it compares.
    compared: HashSet<String>,
    /// It tests `getClass()` against the argument's.
    exact: bool,
    /// The declaring class's own instance fields that are not `transient`, with what each holds.
    fields: HashMap<String, Held>,
}

/// Whether the `equals` that `declaring` passes down to `own` is identity by design.
pub fn by_design(context: &Context, own: &str, declaring: &ClassInfo) -> bool {
    let index = context.resolver.index;
    // A class below the declaring one with a `hashCode()` of its own hashes what the inherited `equals` leaves out.
    let mut below = Some(own.to_string());
    while let Some(name) = below.filter(|name| *name != declaring.name) {
        let Some(info) = index.get(&name) else { return false };
        if info.methods.iter().any(|method| method.name == "hashCode" && method.parameters.is_empty()) {
            return false;
        }
        below = info.superclass.clone();
    }
    let Some(reading) = read(context, declaring) else { return false };
    let keys = |field: &String| index.field(&declaring.name, field).is_some_and(|(_, field)| persistence(&field.annotations, KEYS));
    let persistent = index.get(own).is_some_and(|info| persistence(&info.class_annotations, PERSISTENT))
        && persistence(&declaring.class_annotations, MAPPED)
        && reading.compared.iter().all(keys);
    let omitted: Vec<Held> = reading.fields.iter().filter(|(field, _)| !reading.compared.contains(*field)).map(|(_, held)| *held).collect();
    let own = reading.compared.iter().all(|field| reading.fields.contains_key(field));
    let keyed = reading.exact && own && omitted.contains(&Held::State) && !omitted.contains(&Held::Unknown);
    !reading.compared.is_empty() && (persistent || keyed)
}

fn read(context: &Context, declaring: &ClassInfo) -> Option<Reading> {
    if let Some(class) = context.classes.get(&declaring.name) {
        return read_in(context, *class, &declaring.name);
    }
    let within = |other: &Context| read_in(other, *other.classes.get(&declaring.name)?, &declaring.name);
    context.elsewhere.within(context.project, &declaring.name, within).flatten()
}

fn read_in<'a>(context: &Context<'a>, class: Node<'a>, name: &str) -> Option<Reading> {
    let members = class.child_by_field_name("body").map(named_children).unwrap_or_default();
    let instance = members.iter().filter(|member| member.kind() == "field_declaration" && !has_modifier(**member, "static"));
    let names: Vec<String> = instance
        .filter(|member| !has_modifier(**member, "transient"))
        .flat_map(|member| declarators(*member))
        .filter_map(|declarator| declarator.child_by_field_name("name").map(|written| context.text(written).to_string()))
        .collect();
    let equals = members.iter().find(|member| {
        let parameters = member.child_by_field_name("parameters");
        let named = member.child_by_field_name("name").is_some_and(|written| context.text(written) == "equals");
        member.kind() == "method_declaration" && named && takes(&context.resolver.parameters(parameters).0, OBJECT)
    });
    let equals = equals?;
    let body = equals.child_by_field_name("body")?;
    let argument = argument_names(context, *equals, body);
    let mut reading = Reading { compared: HashSet::new(), exact: false, fields: HashMap::new() };
    let mut closed = true;
    walk(body, |node| {
        reading.exact |= compares_classes(context, &argument, node);
        match node.kind() {
            "method_invocation" => match getter(context, class, node) {
                Some(field) => {
                    reading.compared.insert(field);
                }
                None => closed &= comparing(context, node),
            },
            "identifier" | "field_access" => {
                let Some((holder, field)) = super::super::fields::field_key(context, node) else { return };
                let constant = context.resolver.index.field(&holder, &field).is_some_and(|(_, found)| found.flags & flag::STATIC != 0);
                if holder == name {
                    reading.compared.extend((!constant).then_some(field));
                } else {
                    closed &= constant;
                }
            }
            _ => {}
        }
    });
    reading.fields = held(context, &members, name, names, &reading.compared);
    closed.then_some(reading)
}

/// A call `equals` makes only to compare: one of `COMPARING`, or `equals(Object)` on a value other than `this` or
/// `super`, as the call resolves.
fn comparing(context: &Context, call: Node) -> bool {
    let Some(resolved) = context.resolver.resolve_call(call) else { return false };
    let value = call.child_by_field_name("object").is_some_and(|object| !matches!(object.kind(), "this" | "super"));
    let equals = value && resolved.method.name == "equals" && takes(&resolved.method.parameters, OBJECT);
    equals || COMPARING.contains(&(resolved.declaring.as_str(), resolved.method.name.as_str()))
}

/// What each of `names`, instance fields of the class `name`, holds, by the writes in the class's methods and
/// constructors.
fn held<'a>(context: &Context<'a>, members: &[Node<'a>], name: &str, names: Vec<String>, compared: &HashSet<String>) -> HashMap<String, Held> {
    let mut writes: HashMap<String, Vec<Held>> = names.iter().map(|field| (field.clone(), Vec::new())).collect();
    // Each write with what it holds and, for one from a parameter, the method and the parameters it stores.
    let mut seen: Vec<(String, Held, usize, Vec<String>)> = Vec::new();
    // The method and parameter of every value a compared field is written from.
    let mut flows: HashSet<(usize, String)> = HashSet::new();
    // The fields a compared field is written or initialized from, and whether one is written from a local.
    let mut fed: HashSet<String> = HashSet::new();
    let mut opaque = false;
    let none = HashSet::new();
    for member in members.iter().filter(|member| member.kind() == "field_declaration") {
        for declarator in declarators(*member) {
            let field = declarator.child_by_field_name("name").map(|name| context.text(name).to_string()).unwrap_or_default();
            let Some(value) = declarator.child_by_field_name("value").filter(|_| compared.contains(&field)) else { continue };
            let read = reads(context, name, &none, value);
            fed.extend(read.fields);
            opaque |= read.local;
        }
    }
    let own = |node: Node| super::super::fields::field_key(context, unwrap(node)).filter(|(holder, _)| holder == name).map(|(_, field)| field);
    for member in members.iter().filter(|member| matches!(member.kind(), "method_declaration" | "constructor_declaration")) {
        let list = member.child_by_field_name("parameters").map(named_children).unwrap_or_default();
        let parameters: HashSet<&str> = list.iter().filter_map(|parameter| parameter.child_by_field_name("name")).map(|name| context.text(name)).collect();
        let method = member.child_by_field_name("name").map(|name| context.text(name));
        let cache = list.is_empty() && matches!(method, Some("hashCode" | "toString"));
        let Some(body) = member.child_by_field_name("body") else { continue };
        let mut found: Vec<(String, Option<Node>)> = Vec::new();
        walk(body, |node| match node.kind() {
            "assignment_expression" => {
                let plain = node.child_by_field_name("operator").is_some_and(|operator| operator.kind() == "=");
                let Some(field) = node.child_by_field_name("left").and_then(own) else { return };
                found.push((field, node.child_by_field_name("right").filter(|_| plain)));
            }
            "update_expression" => found.extend(named_children(node).into_iter().find_map(own).map(|field| (field, None))),
            _ => {}
        });
        // A parameter the method stores in a field as it is: a value another field takes, not one of its own.
        let taken: Vec<(&str, &str)> = found
            .iter()
            .filter_map(|(field, value)| value.map(unwrap).filter(|value| value.kind() == "identifier").map(|value| (field.as_str(), context.text(value))))
            .filter(|(_, value)| parameters.contains(value))
            .collect();
        for (field, value) in &found {
            let read = value.map(|value| reads(context, name, &parameters, value));
            if compared.contains(field) {
                flows.extend(read.iter().flat_map(|read| read.parameters.iter().map(|parameter| (member.id(), parameter.clone()))));
                fed.extend(read.iter().flat_map(|read| read.fields.iter().cloned()));
                opaque |= read.as_ref().is_some_and(|read| read.local);
            }
            let free: Vec<String> = read
                .iter()
                .flat_map(|read| read.parameters.iter())
                .filter(|parameter| !taken.iter().any(|(other, taken)| other != field && taken == parameter))
                .cloned()
                .collect();
            let kind = match read {
                _ if cache => Held::Cache,
                None => Held::Unknown,
                Some(_) if !free.is_empty() => Held::State,
                Some(read) if !read.other && (read.own || !read.parameters.is_empty()) => Held::Derived,
                Some(_) => Held::Unknown,
            };
            seen.push((field.clone(), kind, member.id(), free));
        }
    }
    // A value stored from a parameter that also goes into a compared field, or read by one, may be determined by the
    // compared ones; so may any field when a compared one is written from a local.
    for (field, kind, member, free) in seen {
        let computed = opaque || fed.contains(&field) || free.iter().all(|parameter| flows.contains(&(member, parameter.clone())));
        let mixed = kind == Held::State && computed;
        writes.entry(field).and_modify(|kinds| kinds.push(if mixed { Held::Unknown } else { kind }));
    }
    writes
        .into_iter()
        .map(|(field, kinds)| {
            let held = if kinds.contains(&Held::Cache) {
                Held::Cache
            } else if kinds.contains(&Held::State) {
                Held::State
            } else if !kinds.is_empty() && kinds.iter().all(|kind| *kind == Held::Derived) {
                Held::Derived
            } else {
                Held::Unknown
            };
            (field, held)
        })
        .collect()
}

/// What a value written to a field reads.
#[derive(Default)]
struct Reads {
    /// The class's own instance fields, on `this`.
    own: bool,
    /// Their names.
    fields: HashSet<String>,
    /// A name that is no field, parameter or constant: a local, which may hold any field.
    local: bool,
    /// The writing method's parameters.
    parameters: HashSet<String>,
    /// Anything else: a call, a local, another object's field.
    other: bool,
}

fn reads(context: &Context, name: &str, parameters: &HashSet<&str>, value: Node) -> Reads {
    let mut found = Reads::default();
    let mut pending = vec![value];
    while let Some(node) = pending.pop() {
        let key = super::super::fields::field_key(context, node);
        let constant = key.as_ref().is_some_and(|(holder, field)| context.resolver.index.field(holder, field).is_some_and(|(_, found)| found.flags & flag::STATIC != 0));
        let on_this = node.kind() == "identifier" || node.child_by_field_name("object").is_some_and(|object| object.kind() == "this");
        match node.kind() {
            "identifier" | "field_access" if constant => {}
            "identifier" | "field_access" if on_this && key.as_ref().is_some_and(|(holder, _)| holder == name) => {
                found.own = true;
                found.fields.extend(key.map(|(_, field)| field));
            }
            "identifier" if parameters.contains(context.text(node)) => {
                found.parameters.insert(context.text(node).to_string());
            }
            "identifier" => {
                found.other = true;
                found.local = true;
            }
            "field_access" => {
                found.other = true;
                pending.extend(node.child_by_field_name("object"));
            }
            kind => {
                found.other |= matches!(kind, "method_invocation" | "object_creation_expression" | "lambda_expression" | "method_reference" | "array_access");
                let skipped = node.child_by_field_name("name").filter(|_| kind == "method_invocation").map(|name| name.id());
                pending.extend(named_children(node).into_iter().filter(|child| Some(child.id()) != skipped));
            }
        }
    }
    found
}

/// The field a call without arguments to a method of `class` reads, when its whole body is `return field;`.
fn getter(context: &Context, class: Node, call: Node) -> Option<String> {
    let none = call.child_by_field_name("arguments").is_some_and(|list| list.named_child_count() == 0);
    let resolved = context.resolver.resolve_call(call).filter(|_| none)?;
    let owner = context.classes.get(&resolved.declaring).filter(|owner| owner.id() == class.id())?;
    let members = owner.child_by_field_name("body").map(named_children).unwrap_or_default();
    let method = members.into_iter().find(|member| {
        let named = member.child_by_field_name("name").is_some_and(|name| context.text(name) == resolved.method.name);
        let bare = member.child_by_field_name("parameters").is_some_and(|list| list.named_child_count() == 0);
        member.kind() == "method_declaration" && named && bare
    })?;
    let statements = method.child_by_field_name("body").map(named_children).unwrap_or_default();
    let [statement] = statements[..] else { return None };
    let value = named_children(statement).into_iter().next().filter(|_| statement.kind() == "return_statement")?;
    let (holder, field) = super::super::fields::field_key(context, unwrap(value))?;
    (resolved.declaring == holder).then_some(field)
}

/// Which object a `getClass()` call asks: the receiver of `equals` (`this` or bare), or its argument (the
/// parameter, a local cast from it, or a cast of it).
#[derive(PartialEq)]
enum Side {
    Receiver,
    Argument,
}

fn class_call(context: &Context, argument: &HashSet<String>, node: Option<Node>) -> Option<Side> {
    let node = node.map(unwrap).filter(|node| node.kind() == "method_invocation")?;
    let named = node.child_by_field_name("name").is_some_and(|name| context.text(name) == "getClass");
    let bare = node.child_by_field_name("arguments").is_some_and(|list| list.named_child_count() == 0);
    if !(named && bare) {
        return None;
    }
    let Some(object) = node.child_by_field_name("object").map(unwrap) else { return Some(Side::Receiver) };
    let object = if object.kind() == "cast_expression" { object.child_by_field_name("value").map(unwrap)? } else { object };
    match object.kind() {
        "this" => Some(Side::Receiver),
        "identifier" if argument.contains(context.text(object)) => Some(Side::Argument),
        _ => None,
    }
}

/// `getClass() != o.getClass()`, `==` or `getClass().equals(o.getClass())`, one side on the receiver and the other
/// on the argument: only objects of one class are equal.
fn compares_classes(context: &Context, argument: &HashSet<String>, node: Node) -> bool {
    let (left, right) = match node.kind() {
        "binary_expression" if matches!(node.child_by_field_name("operator").map(|operator| operator.kind()), Some("==" | "!=")) => {
            (node.child_by_field_name("left"), node.child_by_field_name("right"))
        }
        "method_invocation" if node.child_by_field_name("name").is_some_and(|name| context.text(name) == "equals") => {
            (node.child_by_field_name("object"), node.child_by_field_name("arguments").and_then(|list| list.named_child(0)))
        }
        _ => return false,
    };
    let sides = [class_call(context, argument, left), class_call(context, argument, right)];
    sides.contains(&Some(Side::Receiver)) && sides.contains(&Some(Side::Argument))
}

/// The names that stand for the argument of `equals`: its parameter and every local initialized with a cast of it.
fn argument_names(context: &Context, equals: Node, body: Node) -> HashSet<String> {
    let list = equals.child_by_field_name("parameters").map(named_children).unwrap_or_default();
    let mut names: HashSet<String> = list.iter().filter_map(|parameter| parameter.child_by_field_name("name")).map(|name| context.text(name).to_string()).collect();
    let parameter = names.clone();
    walk(body, |node| {
        let Some(value) = node.child_by_field_name("value").map(unwrap).filter(|_| node.kind() == "variable_declarator") else { return };
        let cast = value.kind() == "cast_expression"
            && value.child_by_field_name("value").map(unwrap).is_some_and(|inner| inner.kind() == "identifier" && parameter.contains(context.text(inner)));
        if cast {
            names.extend(node.child_by_field_name("name").map(|name| context.text(name).to_string()));
        }
    });
    names
}
