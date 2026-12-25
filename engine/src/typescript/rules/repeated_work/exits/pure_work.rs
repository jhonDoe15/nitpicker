//! `pure-work.mts`: expressions built only from steps without effects, and the steps that cost something.
use crate::typescript::rules::repeated_runs::{is_function, member_name, some_node};
use crate::typescript::rules::repeated_work::calls::is_fs_call;
use crate::typescript::rules::repeated_work::{is_global, plain};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const FS_READS: &[&str] = &[
    "readFile",
    "readFileSync",
    "readdir",
    "readdirSync",
    "readJson",
    "readJsonSync",
];
const PURE_STEPS: &[&str] = &[
    "concat",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "flat",
    "flatMap",
    "includes",
    "indexOf",
    "join",
    "map",
    "reduce",
    "slice",
    "some",
    "split",
    "toLowerCase",
    "toReversed",
    "toSorted",
    "toUpperCase",
    "trim",
];
const CALLBACK_STEPS: &[&str] = &[
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "flatMap",
    "map",
    "reduce",
    "some",
];
const PURE_GLOBAL_CALLS: &[&str] = &[
    "Array.from",
    "Object.entries",
    "Object.fromEntries",
    "Object.keys",
    "Object.values",
];
const PURE_CONSTRUCTORS: &[&str] = &["Map", "Set"];
const PLAIN: &[&str] = &[
    "Identifier",
    "Literal",
    "MemberExpression",
    "TemplateLiteral",
    "BinaryExpression",
    "LogicalExpression",
    "ConditionalExpression",
    "UnaryExpression",
    "ArrayExpression",
    "ObjectExpression",
    "Property",
    "SpreadElement",
    "ChainExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "PrivateIdentifier",
    "ThisExpression",
    "TemplateElement",
];

fn is_global_name(scopes: &Scopes, node: Node) -> bool {
    node.is("Identifier") && is_global(scopes, node)
}

fn name_of(callee: Node) -> String {
    let name = if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        member_name(callee)
    };
    name.unwrap_or_default()
}

/// `isFsRead`: a read of a file or directory from a file system package.
pub fn is_fs_read(scopes: &Scopes, callee: Node) -> bool {
    FS_READS.contains(&name_of(callee).as_str()) && is_fs_call(scopes, callee)
}

fn global_call_name(scopes: &Scopes, callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return if is_global_name(scopes, callee) {
            callee.name().map(Cow::into_owned)
        } else {
            None
        };
    }
    if !callee.is("MemberExpression") {
        return None;
    }
    let owner = plain(callee.node("object")?);
    if !is_global_name(scopes, owner) {
        return None;
    }
    Some(format!(
        "{}.{}",
        owner.name().unwrap_or_default(),
        member_name(callee).unwrap_or_default()
    ))
}

fn callback_body(function: Node) -> Option<Node> {
    if !is_function(function) || function.flag("async") || function.flag("generator") {
        return None;
    }
    function.node("body").filter(|body| !body.is("BlockStatement"))
}

fn argument_parts(call: Node) -> Option<Vec<Node>> {
    let mut parts = Vec::new();
    for argument in call.list("arguments") {
        let argument = argument?;
        parts.push(if is_function(argument) {
            callback_body(argument)?
        } else {
            argument
        });
    }
    Some(parts)
}

fn is_pure_global_call(scopes: &Scopes, callee: Node) -> bool {
    global_call_name(scopes, callee).is_some_and(|name| PURE_GLOBAL_CALLS.contains(&name.as_str()))
}

fn call_parts<'v>(scopes: &Scopes, call: Node<'v>) -> Option<Vec<Node<'v>>> {
    let callee = plain(call.node("callee")?);
    let takes_callback = CALLBACK_STEPS.contains(&member_name(callee).unwrap_or_default().as_str());
    let first = call.list("arguments").first().copied().flatten();
    if takes_callback && first.and_then(callback_body).is_none() {
        return None;
    }
    let parts = argument_parts(call)?;
    if is_pure_global_call(scopes, callee) {
        return Some(parts);
    }
    if callee.is("MemberExpression") && PURE_STEPS.contains(&member_name(callee).unwrap_or_default().as_str()) {
        let mut all = vec![callee.node("object")?];
        all.extend(parts);
        return Some(all);
    }
    None
}

fn pure_parts<'v>(scopes: &Scopes, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let value = plain(node);
    match value.kind() {
        "AwaitExpression" => Some(vec![value.node("argument")?]),
        "CallExpression" => call_parts(scopes, value),
        "NewExpression" => {
            let callee = value.node("callee")?;
            let pure = callee.is("Identifier")
                && PURE_CONSTRUCTORS.contains(&callee.name().unwrap_or_default().as_ref())
                && is_global(scopes, callee);
            if pure {
                value.list("arguments").into_iter().collect()
            } else {
                None
            }
        }
        kind if PLAIN.contains(&kind) => Some(value.children()),
        _ => None,
    }
}

/// `isPureWork`: the expression and everything it is made of are steps without effects.
pub fn is_pure_work(scopes: &Scopes, node: Node) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let Some(next) = pure_parts(scopes, pending[index]) else {
            return false;
        };
        pending.extend(next);
        index += 1;
    }
    true
}

fn is_costly_step(scopes: &Scopes, node: Node) -> bool {
    if node.is("NewExpression") {
        return !node.list("arguments").is_empty();
    }
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")).map(plain) else {
        return false;
    };
    is_pure_global_call(scopes, callee) || CALLBACK_STEPS.contains(&member_name(callee).unwrap_or_default().as_str())
}

/// `isCostly`: a step under the node that walks a list or builds a collection.
pub fn is_costly(scopes: &Scopes, node: Node) -> bool {
    some_node(node, &mut |child| is_costly_step(scopes, child))
}
