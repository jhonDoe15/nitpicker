//! `stream-sources.mts`: whether the expression a `for await` loop reads is a stream, a generator or a
//! cursor, as opposed to an array that is already in memory.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;
use std::collections::HashSet;

const WRAPPERS: &[&str] = &[
    "ChainExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const ARRAY_METHODS: &[&str] = &[
    "concat",
    "filter",
    "flat",
    "flatMap",
    "map",
    "slice",
    "toReversed",
    "toSorted",
    "toSpliced",
];
const ARRAY_STATICS: &[(&str, &[&str])] = &[
    ("Array", &["from", "of"]),
    ("Object", &["entries", "keys", "values"]),
    ("Promise", &["all", "allSettled"]),
];

/// `unwrapped`: under awaits, optional chains and type assertions, repeatedly.
pub fn unwrapped(mut node: Node) -> Node {
    loop {
        let inner = if node.is("AwaitExpression") {
            node.node("argument")
        } else if WRAPPERS.contains(&node.kind()) {
            node.node("expression")
        } else {
            None
        };
        match inner {
            Some(inner) => node = inner,
            None => return node,
        }
    }
}

/// `memberName`: the name of a plain member, or the string a computed one reads.
fn member_name(node: Node) -> Option<String> {
    if !node.is("MemberExpression") {
        return None;
    }
    let property = node.node("property")?;
    if !node.flag("computed") {
        return property.is("Identifier").then(|| name_of(Some(property))).flatten();
    }
    let is_text = property.is("Literal") && matches!(property.get("value"), Value::Text(..));
    if is_text {
        property.text("value").map(Cow::into_owned)
    } else {
        None
    }
}

fn is_array_call(call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"))
    else {
        return false;
    };
    let name = member_name(callee).unwrap_or_default();
    let owner = callee.node("object").map(unwrapped);
    let owner_name = owner
        .filter(|owner| owner.is("Identifier"))
        .and_then(|owner| name_of(Some(owner)));
    if let Some(statics) = owner_name.and_then(|owner| ARRAY_STATICS.iter().find(|(known, _)| *known == owner)) {
        return statics.1.contains(&name.as_str());
    }
    ARRAY_METHODS.contains(&name.as_str())
}

fn is_array_value(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("ArrayExpression") || (value.is("CallExpression") && is_array_call(value))
}

fn initializer_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    let value = unwrapped(node);
    if !value.is("Identifier") {
        return None;
    }
    let definitions = defs(scopes, value);
    definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)
        .and_then(|definition| definition.node.node("init"))
}

fn is_array_expression<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut visited = HashSet::new();
    let mut last = node;
    let mut current = node;
    loop {
        visited.insert(current.index);
        match initializer_of(scopes, current).filter(|next| !visited.contains(&next.index)) {
            Some(next) => {
                last = next;
                current = next;
            }
            None => break,
        }
    }
    is_array_value(last)
}

/// `isStreamSource`.
pub fn is_stream_source<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    !is_array_expression(scopes, node) && !scopes.ask(|types| types.is_list(node))
}

/// `isArrayLiteral`: an array literal under the wrappers of `unwrapped`.
pub fn is_array_literal(init: Option<Node>) -> bool {
    init.is_some_and(|init| unwrapped(init).is("ArrayExpression"))
}
