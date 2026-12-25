//! `tables/reads.mts`: how a name is read, and the function it stands for.
use crate::typescript::rules::repeated_runs::{is_function, outer_of};
use crate::typescript::rules::repeated_work::{code_nodes, is_const_declarator};
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;

fn member_of(name: Node) -> Option<Node> {
    let outer = outer_of(name);
    outer
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(outer))
}

fn is_called(member: Node) -> bool {
    let read = outer_of(member);
    read.parent()
        .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(read))
}

/// `isMemberRead`: a member of the name is read, not called.
pub fn is_member_read(name: Node) -> bool {
    member_of(name).is_some_and(|member| !is_called(member))
}

/// `isMethodOwner`: a method of the name is called.
pub fn is_method_owner(name: Node) -> bool {
    member_of(name).is_some_and(is_called)
}

/// `isPolling`: a loop without items that waits for something.
pub fn is_polling(code: Node) -> bool {
    matches!(code.kind(), "DoWhileStatement" | "WhileStatement")
        && code_nodes(code).into_iter().any(|node| node.is("AwaitExpression"))
}

/// `functionMade`.
pub fn function_made<'v>(definition: &Def<'v>) -> Option<Node<'v>> {
    let made = match definition.kind {
        DefKind::Variable if is_const_declarator(definition.node) => definition.node.node("init")?,
        DefKind::FunctionName => definition.node,
        _ => return None,
    };
    is_function(made).then_some(made)
}
