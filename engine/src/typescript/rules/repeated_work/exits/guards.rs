//! `early-guards.mts` and `type-queries.mts`: an `if` that leaves early without reading a name, and the checker
//! queries a guard can skip.
use crate::typescript::rules::repeated_runs::{is_function, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, plain, reads_name, reads_only_fixed};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const EXITS: &[&str] = &[
    "BreakStatement",
    "ContinueStatement",
    "ReturnStatement",
    "ThrowStatement",
];
const TYPE_QUERIES: &[&str] = &[
    "getApparentType",
    "getContextualType",
    "getPropertiesOfType",
    "getResolvedSignature",
    "getSignaturesOfType",
    "getSymbolAtLocation",
    "getTypeAtLocation",
    "getTypeOfSymbol",
    "getTypeOfSymbolAtLocation",
    "typeToString",
];
const UNSETTLED: &[&str] = &[
    "AssignmentExpression",
    "AwaitExpression",
    "NewExpression",
    "UpdateExpression",
    "YieldExpression",
];

fn ends_in_exit(statement: Node) -> bool {
    if statement.is("BlockStatement") {
        return statement
            .nodes("body")
            .last()
            .is_some_and(|last| EXITS.contains(&last.kind()));
    }
    EXITS.contains(&statement.kind())
}

fn calls_reader(scopes: &Scopes, node: Node, name: &str) -> bool {
    some_node(node, &mut |child| {
        let Some(callee) = child
            .node("callee")
            .filter(|callee| child.is("CallExpression") && callee.is("Identifier"))
        else {
            return false;
        };
        first_def(scopes, callee).is_some_and(|definition| reads_name(definition.node, name))
    })
}

/// `isEarlyExit`: an `if` without `else` whose branch ends in an exit, and that never reads the name.
pub fn is_early_exit(scopes: &Scopes, statement: Option<Node>, name: &str) -> bool {
    let Some(statement) =
        statement.filter(|statement| statement.is("IfStatement") && statement.node("alternate").is_none())
    else {
        return false;
    };
    let (Some(test), Some(consequent)) = (statement.node("test"), statement.node("consequent")) else {
        return false;
    };
    ends_in_exit(consequent)
        && !reads_name(test, name)
        && !reads_name(consequent, name)
        && !calls_reader(scopes, statement, name)
}

/// `isSettledAcrossAwait`.
pub fn is_settled_across_await(scopes: &Scopes, test: Node) -> bool {
    reads_only_fixed(scopes, test, false)
}

fn is_checker_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == "checker" || lower == "typechecker"
}

fn receiver_name(callee: Node) -> String {
    let Some(owner) = callee.node("object").map(plain) else {
        return String::new();
    };
    let name = if owner.is("MemberExpression") {
        member_name(owner)
    } else {
        owner.name().map(Cow::into_owned)
    };
    name.unwrap_or_default()
}

/// `isTypeQuery`: a query of the type checker.
pub fn is_type_query(node: Node) -> bool {
    let call = plain(node);
    let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")).map(plain) else {
        return false;
    };
    callee.is("MemberExpression")
        && TYPE_QUERIES.contains(&member_name(callee).unwrap_or_default().as_str())
        && is_checker_name(&receiver_name(callee))
}

fn is_guard_name(name: &str) -> bool {
    let rest = name.strip_prefix("is").or_else(|| name.strip_prefix("has"));
    rest.and_then(|rest| rest.chars().next())
        .is_some_and(|next| next.is_ascii_uppercase())
}

fn is_guard_call(node: Node) -> bool {
    let Some(callee) = node.node("callee").map(plain) else {
        return false;
    };
    let name = if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        member_name(callee)
    };
    is_guard_name(&name.unwrap_or_default())
        && node
            .nodes("arguments")
            .into_iter()
            .all(|argument| !some_node(argument, &mut |child| child.is("CallExpression")))
}

/// `isGuardTest`: a test that only reads values and calls guards.
pub fn is_guard_test(test: Node) -> bool {
    !some_node(test, &mut |child| {
        UNSETTLED.contains(&child.kind()) || is_function(child) || (child.is("CallExpression") && !is_guard_call(child))
    })
}
