//! The places inside functions that write to an object: what runs while the module loads is another rule's.
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

const MUTATING: [&str; 12] =
    ["set", "add", "push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin", "clear"];
const MERGES: [(&str, &[&str]); 2] = [
    ("Object", &["assign", "defineProperty", "defineProperties", "setPrototypeOf"]),
    ("Reflect", &["set", "defineProperty", "deleteProperty", "setPrototypeOf"]),
];

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Change {
    /// A property is assigned, counted or deleted; `None` when its name is computed.
    Property(Option<String>),
    Merge,
    Method(String),
}

pub struct Write<'b> {
    pub at: u32,
    pub object: &'b Expression<'b>,
    pub change: Change,
}

fn is_target(nodes: &Nodes, id: NodeId, member: Span) -> bool {
    let at = |target: Option<Span>| target == Some(member);
    match nodes.above(id).1 {
        AstKind::AssignmentExpression(assignment) => {
            at(assignment.left.as_simple_assignment_target().map(GetSpan::span))
        }
        AstKind::UpdateExpression(update) => at(Some(update.argument.span())),
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::ForOfStatement(each) => at(Some(each.left.span())),
        AstKind::ForInStatement(each) => at(Some(each.left.span())),
        AstKind::ArrayAssignmentTarget(_) | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}

fn merged<'b>(nodes: &Nodes, call: &'b CallExpression<'b>) -> Option<Write<'b>> {
    let member = call.callee.get_inner_expression().as_member_expression()?;
    let method = member.static_property_name()?;
    if let Expression::Identifier(owner) = member.object().get_inner_expression()
        && nodes.symbol(owner).is_none()
        && MERGES.iter().any(|(name, methods)| owner.name == *name && method.as_str().is_some_and(|method| methods.contains(&method)))
    {
        let object = call.arguments.first().and_then(Argument::as_expression)?;
        return Some(Write { at: call.span.start, object, change: Change::Merge });
    }
    let method = method.as_str()?;
    let change = Change::Method(method.to_string());
    let listed = MUTATING.contains(&method) || method == "delete";
    listed.then(|| Write { at: call.span.start, object: member.object(), change })
}

fn written<'b>(nodes: &Nodes<'b>, id: NodeId, kind: AstKind<'b>) -> Option<Write<'b>> {
    match kind {
        AstKind::StaticMemberExpression(member) if is_target(nodes, id, member.span) => {
            let change = Change::Property(Some(member.property.name.as_str().to_string()));
            Some(Write { at: member.span.start, object: &member.object, change })
        }
        AstKind::ComputedMemberExpression(member) if is_target(nodes, id, member.span) => {
            let name = member.static_property_name().and_then(|name| name.as_str().map(String::from));
            Some(Write { at: member.span.start, object: &member.object, change: Change::Property(name) })
        }
        AstKind::CallExpression(call) => merged(nodes, call),
        _ => None,
    }
}

/// The writes of the file that sit in a function, in source order.
pub fn all<'b>(nodes: &Nodes<'b>) -> Vec<Write<'b>> {
    let every = nodes.semantic.nodes().iter();
    let mut found: Vec<Write> = every
        .filter_map(|node| written(nodes, node.id(), node.kind()).filter(|_| nodes.function(node.id()).is_some()))
        .collect();
    found.sort_by_key(|write| write.at);
    found
}
