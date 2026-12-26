//! `isUnderDeadline` (`deadline-guard.mts`): a timeout or a race covers the calls, so waiting for a slot could end
//! them.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::text_of;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static DEADLINE_CALLEE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)timeout|deadline|race|abort|\.any$").expect("pattern"));

fn under_deadline_call(context: &Context, node: Node) -> bool {
    node.ancestors()
        .take_while(|ancestor| !is_function(*ancestor))
        .filter(|ancestor| ancestor.is("CallExpression"))
        .filter_map(|call| call.node("callee"))
        .any(|callee| DEADLINE_CALLEE.is_match(text_of(context, callee)))
}

fn bound_name(call: Node) -> Option<Node> {
    let parent = call.parent()?;
    let declarator = if parent.is("AwaitExpression") {
        parent.parent()?
    } else {
        parent
    };
    declarator
        .is("VariableDeclarator")
        .then(|| declarator.node("id"))
        .flatten()
        .filter(|id| id.is("Identifier"))
}

fn is_used_under_deadline(context: &Context, name: Node) -> bool {
    let Some((_, scopes)) = context.estree else {
        return false;
    };
    scopes.variable_named(name).is_some_and(|symbol| {
        scopes
            .references_with_types(symbol)
            .iter()
            .any(|reference| reference.identifier != name && under_deadline_call(context, reference.identifier))
    })
}

pub fn is_under_deadline(context: &Context, call: Node) -> bool {
    under_deadline_call(context, call) || bound_name(call).is_some_and(|name| is_used_under_deadline(context, name))
}
