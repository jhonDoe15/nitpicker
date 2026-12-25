//! A null test of a parameter that no caller hands null to: the null way of the test is never taken, so what follows
//! on it is not reported (#4079, #4080). Two proofs count, for a parameter nothing assigns:
//! - it is marked never null, on the parameter or by a default (`marks::nonnull_parameters`);
//! - the method is private and carries no annotation a framework could call it by, the file has a call of it and no
//!   method reference of its name, and every call hands over a value that cannot be null there: `this`, a new object, a
//!   string literal, or a local or parameter nothing assigns that the caller dereferences in a statement or `if`
//!   condition always run before the call.
use super::super::Context;
use super::chain::{assigned, kept};
use super::effects::Unit;
use super::forward::{Kind, NULL, Origin, Site};
use super::marks;
use super::paths::strip;
use crate::engine::source::{ancestor, children, named_children, parent, walk};
use crate::java::helpers::arguments;
use crate::java::types::model::{Method, Type, flag};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// Annotations that never make a framework call the method.
const PLAIN: &[&str] = &["SuppressWarnings", "Nullable", "Deprecated", "SafeVarargs"];

/// The calls of a file by the name they call, and the names its method references give: read once per file.
#[derive(Default)]
pub struct Calls<'a>(OnceCell<Named<'a>>);

#[derive(Default)]
struct Named<'a> {
    calls: HashMap<&'a str, Vec<Node<'a>>>,
    referenced: HashSet<&'a str>,
}

impl<'a> Calls<'a> {
    fn named(&self, context: &Context<'a>) -> &Named<'a> {
        self.0.get_or_init(|| {
            let mut found = Named::default();
            let text = |node: Node<'a>| context.file.text.get(node.byte_range()).unwrap_or_default();
            walk(context.file.tree.root_node(), |node| match node.kind() {
                "method_reference" => found.referenced.extend(children(node).last().map(|name| text(*name))),
                "method_invocation" => {
                    if let Some(name) = node.child_by_field_name("name") {
                        found.calls.entry(text(name)).or_default().push(node);
                    }
                }
                _ => {}
            });
            found
        })
    }
}

/// Whether the value a site dereferences is null only where a test of the parameter `name` says so, and no caller
/// hands null to it.
pub fn never_null<'a>(unit: &Unit<'_, 'a>, calls: &Calls<'a>, origin: &Origin, site: &Site, name: &str) -> bool {
    if site.tag == NULL || !matches!(origin.kind, Kind::Tested | Kind::TestedByCall) {
        return false;
    }
    let context = unit.finder.context;
    let Some(method) = parent(unit.body).filter(|method| method.kind() == "method_declaration") else {
        return false;
    };
    let Some(parameters) = method.child_by_field_name("parameters") else {
        return false;
    };
    let named = |parameter: Node| {
        parameter
            .child_by_field_name("name")
            .is_some_and(|own| context.text(own) == name)
    };
    let parameter = |part: &Node| matches!(part.kind(), "formal_parameter" | "spread_parameter");
    let mut written = named_children(parameters).into_iter().filter(parameter);
    let Some(position) = written.position(named).filter(|_| !assigned(context, name, unit.body)) else {
        return false;
    };
    let Some(known) = declared(context, unit.finder.class, method) else {
        return false;
    };
    let index = context.resolver.index;
    let marked = position < 64 && marks::nonnull_parameters(index, unit.finder.class, known) & 1 << position != 0;
    let private = known.is_private && !called_by_name(context, method);
    marked || (private && every_call(context, calls.named(context), (unit.finder.class, known), position))
}

/// The method of the class that a node declares.
fn declared<'c>(context: &'c Context, class: &str, method: Node) -> Option<&'c Method> {
    let name = context.text(method.child_by_field_name("name")?);
    let types = context.resolver.parameters(method.child_by_field_name("parameters")).0;
    let mut methods = context.resolver.index.get(class)?.methods.iter();
    methods.find(|known| !known.varargs && known.name == name && known.parameters == types)
}

fn called_by_name(context: &Context, method: Node) -> bool {
    let modifiers = children(method)
        .into_iter()
        .filter(|part| part.kind() == "modifiers")
        .flat_map(children);
    modifiers
        .filter(|part| part.kind().ends_with("annotation"))
        .any(|part| {
            let name = part.child_by_field_name("name").map_or("", |name| context.text(name));
            !PLAIN.contains(&name.rsplit('.').next().unwrap_or(name))
        })
}

/// Whether the file calls the method and every call hands over a value that cannot be null.
fn every_call(context: &Context, named: &Named, (class, method): (&str, &Method), position: usize) -> bool {
    if named.referenced.contains(method.name.as_str()) {
        return false;
    }
    let mut called = false;
    for node in named.calls.get(method.name.as_str()).into_iter().flatten() {
        let Some(call) = context.resolver.resolve_call(*node) else {
            return false;
        };
        if call.declaring != class || call.method.parameters != method.parameters {
            continue;
        }
        called = true;
        let given = arguments(*node).get(position).map(|value| strip(*value));
        if !given.is_some_and(|value| cannot_be_null(context, *node, value)) {
            return false;
        }
    }
    called
}

fn cannot_be_null(context: &Context, call: Node, value: Node) -> bool {
    match value.kind() {
        "this" | "object_creation_expression" | "string_literal" => true,
        "identifier" => dereferenced_before(context, call, value),
        _ => false,
    }
}

/// Whether the caller dereferences the local on every way to the call.
fn dereferenced_before(context: &Context, call: Node, local: Node) -> bool {
    let mut inner = call;
    while let Some(around) = parent(inner) {
        match around.kind() {
            "lambda_expression" | "class_body" | "method_declaration" | "constructor_declaration" => {
                return false;
            }
            "block" | "constructor_body" => {
                let before = named_children(around)
                    .into_iter()
                    .take_while(|part| part.id() != inner.id());
                if before
                    .filter_map(always_run)
                    .any(|run| dereferences(context, run, local))
                {
                    return true;
                }
            }
            "if_statement" => {
                let condition = around.child_by_field_name("condition");
                let condition = condition.filter(|condition| condition.id() != inner.id());
                if condition.is_some_and(|condition| dereferences(context, condition, local)) {
                    return true;
                }
            }
            _ => {}
        }
        inner = around;
    }
    false
}

/// The part of a statement that runs whenever the statement does.
fn always_run(statement: Node) -> Option<Node> {
    match statement.kind() {
        "local_variable_declaration" | "expression_statement" => Some(statement),
        "if_statement" => statement.child_by_field_name("condition"),
        _ => None,
    }
}

/// Whether running `code` always reads an instance member of the local, which nothing in the caller assigns.
fn dereferences(context: &Context, code: Node, local: Node) -> bool {
    let mut pending = vec![code];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "lambda_expression" | "class_body" | "switch_expression" => continue,
            "method_invocation" | "field_access" => {
                let read = node.child_by_field_name("object").map(strip);
                let of_local = |read: Node| read.kind() == "identifier" && same_local(context, read, local);
                if read.is_some_and(of_local) && !is_static(context, node) {
                    return true;
                }
                pending.extend(children(node));
            }
            "ternary_expression" => pending.extend(node.child_by_field_name("condition")),
            "binary_expression" => {
                let operator = node
                    .child_by_field_name("operator")
                    .map_or("", |operator| context.text(operator));
                pending.extend(node.child_by_field_name("left"));
                pending.extend(
                    node.child_by_field_name("right")
                        .filter(|_| !matches!(operator, "&&" | "||")),
                );
            }
            _ => pending.extend(children(node)),
        }
    }
    false
}

/// Whether a member read through a value is static, or not known: reading it does not need the value.
fn is_static(context: &Context, member: Node) -> bool {
    if member.kind() == "method_invocation" {
        return context
            .resolver
            .resolve_call(member)
            .is_none_or(|call| call.method.is_static);
    }
    let owner = member
        .child_by_field_name("object")
        .and_then(|object| context.resolver.type_of(object));
    let Some((Type::Class(owner, _), name)) = owner.zip(member.child_by_field_name("field")) else {
        return true;
    };
    let field = context.resolver.index.field(&owner, context.text(name));
    field.is_none_or(|(_, field)| field.flags & flag::STATIC != 0)
}

fn same_local(context: &Context, read: Node, local: Node) -> bool {
    let caller = ancestor(local, &["method_declaration", "constructor_declaration"]);
    context.text(read) == context.text(local)
        && caller.is_some_and(|scope| kept(context, read, scope) && kept(context, local, scope))
}
