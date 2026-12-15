//! When an inherited `equals(Object)` is identity by design, so fields a subclass adds stay out of it on purpose
//! (#4044): `equality::equals` asks this before it reports EQ_DOESNT_OVERRIDE_EQUALS outside `--spotbugs-exact`.
//! Only the source of the class that declares `equals` is evidence, read closed: every field the body reads must
//! be one of the declaring class's own (directly, or through a getter of the class that only returns it), and
//! every other call must be one of `getClass`, `isAssignableFrom`, `equals`, `compare` or `deepEquals` on
//! something other than `super`. Anything else, or a class read only from a class file, keeps the finding.
//! Two shapes then count. A persistent class (`@Entity`, `@MappedSuperclass`, `@Embeddable`) inheriting an
//! `equals` that a mapped class declares and that compares only `@Id` fields: entity identity is the primary key.
//! And an `equals` that tests `getClass()` against the argument's and compares a strict subset of its class's own
//! state (instance fields that are not `transient`): it is defined by a key.
use super::super::Context;
use super::equals::takes;
use crate::engine::source::{named_children, walk};
use crate::java::Java;
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{ClassInfo, OBJECT, flag};
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

const PERSISTENCE: [&str; 2] = ["javax.persistence.", "jakarta.persistence."];
const PERSISTENT: &[&str] = &["Entity", "MappedSuperclass", "Embeddable"];
const MAPPED: &[&str] = &["Entity", "MappedSuperclass"];
const KEYS: &[&str] = &["Id", "EmbeddedId"];
/// Calls an `equals` makes to compare what it read, which read no state of their own.
const COMPARING: &[&str] = &["getClass", "isAssignableFrom", "equals", "compare", "deepEquals"];

fn persistence(names: &[String], kinds: &[&str]) -> bool {
    let kind = |name: &String| PERSISTENCE.iter().filter_map(|prefix| name.strip_prefix(prefix)).any(|rest| kinds.contains(&rest));
    names.iter().any(kind)
}

/// What an `equals` body reads, when every part of it is accounted for.
struct Reading {
    /// The declaring class's own fields it compares.
    compared: HashSet<String>,
    /// It tests `getClass()` against the argument's.
    exact: bool,
    /// The declaring class's own instance fields that are not `transient`.
    state: HashSet<String>,
}

/// Whether the `equals` that `declaring` passes down to `own` is identity by design.
pub fn by_design(context: &Context, own: &str, declaring: &ClassInfo) -> bool {
    let Some(reading) = read(context, declaring) else { return false };
    let index = context.resolver.index;
    let keys = |field: &String| index.field(&declaring.name, field).is_some_and(|(_, field)| persistence(&field.annotations, KEYS));
    let persistent = index.get(own).is_some_and(|info| persistence(&info.class_annotations, PERSISTENT))
        && persistence(&declaring.class_annotations, MAPPED)
        && reading.compared.iter().all(keys);
    let partial = reading.compared.len() < reading.state.len();
    let keyed = reading.exact && partial && reading.compared.is_subset(&reading.state);
    !reading.compared.is_empty() && (persistent || keyed)
}

fn read(context: &Context, declaring: &ClassInfo) -> Option<Reading> {
    if let Some(class) = context.classes.get(&declaring.name) {
        return read_in(context, *class, &declaring.name);
    }
    let path = context.project.sources.get(&declaring.name)?;
    let file = crate::engine::runner::parse(&path.into(), &Java)?;
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&context.project.index, &file, &scope);
    let (other, _) = Context::of(&resolver, context.project, context.elsewhere, Some(Vec::new()));
    let class = *other.classes.get(&declaring.name)?;
    read_in(&other, class, &declaring.name)
}

fn read_in(context: &Context, class: Node, name: &str) -> Option<Reading> {
    let members = class.child_by_field_name("body").map(named_children).unwrap_or_default();
    let fields = members.iter().filter(|member| member.kind() == "field_declaration" && !has_modifier(**member, "static"));
    let state = fields
        .filter(|member| !has_modifier(**member, "transient"))
        .flat_map(|member| declarators(*member))
        .filter_map(|declarator| declarator.child_by_field_name("name").map(|written| context.text(written).to_string()))
        .collect();
    let equals = members.iter().find(|member| {
        let parameters = member.child_by_field_name("parameters");
        let named = member.child_by_field_name("name").is_some_and(|written| context.text(written) == "equals");
        member.kind() == "method_declaration" && named && takes(&context.resolver.parameters(parameters).0, OBJECT)
    });
    let body = equals?.child_by_field_name("body")?;
    let mut reading = Reading { compared: HashSet::new(), exact: false, state };
    let mut closed = true;
    walk(body, |node| {
        reading.exact |= compares_classes(context, node);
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
    closed.then_some(reading)
}

/// A call `equals` makes only to compare: one of `COMPARING`, not on `super`.
fn comparing(context: &Context, call: Node) -> bool {
    let named = call.child_by_field_name("name").is_some_and(|name| COMPARING.contains(&context.text(name)));
    named && call.child_by_field_name("object").is_none_or(|object| object.kind() != "super")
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

fn class_call(context: &Context, node: Option<Node>) -> bool {
    let Some(node) = node.map(unwrap).filter(|node| node.kind() == "method_invocation") else { return false };
    let named = node.child_by_field_name("name").is_some_and(|name| context.text(name) == "getClass");
    named && node.child_by_field_name("arguments").is_some_and(|list| list.named_child_count() == 0)
}

/// `getClass() != o.getClass()`, `==` or `getClass().equals(o.getClass())`: only objects of one class are equal.
fn compares_classes(context: &Context, node: Node) -> bool {
    match node.kind() {
        "binary_expression" => {
            let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
            matches!(operator, Some("==" | "!="))
                && class_call(context, node.child_by_field_name("left"))
                && class_call(context, node.child_by_field_name("right"))
        }
        "method_invocation" => {
            let named = node.child_by_field_name("name").is_some_and(|name| context.text(name) == "equals");
            let argument = node.child_by_field_name("arguments").and_then(|list| list.named_child(0));
            named && class_call(context, node.child_by_field_name("object")) && class_call(context, argument)
        }
        _ => false,
    }
}
