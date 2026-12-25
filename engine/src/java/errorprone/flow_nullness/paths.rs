//! Error Prone's access paths (`com.google.errorprone.dataflow.AccessPath`): a local variable, or a chain of field names
//! read from `this`, a local variable or a type. Fields are told apart by name, as Error Prone does.
use super::super::Context;
use crate::java::flow::cfg::unwrap;
use crate::java::types::expr::Binding;
use tree_sitter::Node;

/// What a plain name reads.
pub enum Name<'a> {
    /// A local variable, parameter, loop, catch or pattern variable, by its declaration.
    Local(usize),
    Field(
        &'a crate::java::types::model::ClassInfo,
        &'a crate::java::types::model::Field,
    ),
    /// The engine cannot tell.
    Unknown,
}

pub fn name<'a>(context: &Context<'a>, identifier: Node) -> Name<'a> {
    let text = context.text(identifier);
    match context.resolver.binding(identifier, text) {
        Some(Binding::Field(_, class, field)) => Name::Field(class, field),
        Some(Binding::Local(_)) => declared(context, identifier),
        None if context.resolver.pattern_variable(identifier, text).is_some() => declared(context, identifier),
        None => Name::Unknown,
    }
}

fn declared<'a>(context: &Context<'a>, identifier: Node) -> Name<'a> {
    match super::super::vars::named(context, identifier) {
        Some(super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at)) => Name::Local(at.id()),
        None => Name::Unknown,
    }
}

/// The path of a local variable read by a plain name.
pub fn local(id: usize) -> String {
    format!("L{id}")
}

/// The path of a field read (`AccessPath.fromFieldAccess`): the field names from the outside in, and what they start
/// from. `None` when the chain does not start at a plain name or `this`; `Err` when the engine cannot tell.
pub fn field(context: &Context, access: Node) -> Result<Option<String>, ()> {
    let mut names = Vec::new();
    let mut tree = access;
    loop {
        match tree.kind() {
            "field_access" => {
                let Some(field) = tree.child_by_field_name("field") else {
                    return Err(());
                };
                names.push(context.text(field).to_string());
                let Some(object) = tree.child_by_field_name("object") else {
                    return Err(());
                };
                tree = object;
                if !is_field(context, tree)? {
                    break;
                }
            }
            "identifier" => {
                names.push(context.text(tree).to_string());
                return Ok(Some(chain("", &names)));
            }
            _ => return Ok(None),
        }
    }
    match tree.kind() {
        "this" => Ok(Some(chain("", &names))),
        "super" => Ok(Some(chain("S", &names))),
        "identifier" => match name(context, tree) {
            Name::Local(id) => Ok(Some(chain(&local(id), &names))),
            Name::Field(..) => Err(()),
            Name::Unknown => match context.resolver.receiver(tree) {
                Some(crate::java::types::expr::Receiver::Static(class)) => {
                    Ok(Some(chain(&format!("T{class}"), &names)))
                }
                _ => Err(()),
            },
        },
        "method_invocation" => {
            let accessor = context.resolver.call_formals(tree).is_some_and(|(call, _)| {
                super::calls::auto_value_accessor(context, tree, &call, super::places::arguments(tree).len())
            });
            if accessor { Err(()) } else { Ok(None) }
        }
        _ => Ok(None),
    }
}

/// Whether the tree reads a field (`TreeUtils.isFieldAccess`).
fn is_field(context: &Context, tree: Node) -> Result<bool, ()> {
    match tree.kind() {
        "identifier" => match name(context, tree) {
            Name::Field(..) => Ok(true),
            Name::Local(_) => Ok(false),
            Name::Unknown => context.resolver.receiver(tree).map(|_| false).ok_or(()),
        },
        "field_access" => match context.resolver.receiver(tree) {
            Some(crate::java::types::expr::Receiver::Static(_)) => Ok(false),
            Some(_) => Ok(true),
            None => Err(()),
        },
        _ => Ok(false),
    }
}

fn chain(base: &str, names: &[String]) -> String {
    format!("P{base}|{}", names.join("|"))
}

/// The path a node stands for in the flow graph (`AccessPath.fromNodeIfTrackable`): a local variable, a field read, or
/// the target of an assignment. Parentheses are not nodes there.
pub fn trackable(context: &Context, node: Node) -> Result<Option<String>, ()> {
    let node = unwrap(node);
    match node.kind() {
        "identifier" => match name(context, node) {
            Name::Local(id) => Ok(Some(local(id))),
            Name::Field(..) => field(context, node),
            Name::Unknown => Err(()),
        },
        "field_access" => field(context, node),
        "assignment_expression" => trackable(context, node.child_by_field_name("left").ok_or(())?),
        _ => Ok(None),
    }
}
