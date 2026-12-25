//! `child-events.mts`: the listeners of a child process and what their handlers do.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::walk::walk;
use crate::typescript::rules::support::nodes::{is_function, name_of};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, imported_callee_name};

const CHILD_CALLS: [&str; 4] = ["spawn", "fork", "exec", "execFile"];
const LISTENERS: [&str; 4] = ["on", "once", "addListener", "prependListener"];
const OUTPUT_STREAMS: [&str; 2] = ["stdout", "stderr"];
const QUIET_STDIO: [&str; 2] = ["inherit", "ignore"];
const WRAPPERS: [&str; 5] = [
    "ChainExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];

pub struct Listener<'v> {
    pub event: String,
    pub handler: Option<Node<'v>>,
    pub receiver: Node<'v>,
}

pub struct Child<'v> {
    pub node: Node<'v>,
    pub text: Option<String>,
}

/// The node and everything under it, parents first, in `children` order.
fn descendants(root: Node) -> Vec<Node> {
    walk(root, |_| false)
}

/// `unwrapped` of `stream-sources.mts`: under awaits, optional chains and type assertions.
fn unwrapped(node: Node) -> Node {
    let mut current = node;
    loop {
        let inner = if current.is("AwaitExpression") {
            current.node("argument")
        } else if WRAPPERS.contains(&current.kind()) {
            current.node("expression")
        } else {
            None
        };
        match inner {
            Some(inner) => current = inner,
            None => return current,
        }
    }
}

pub fn listener(call: Node) -> Option<Listener> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let arguments = call.list("arguments");
    let event = arguments
        .first()
        .copied()
        .flatten()
        .filter(|event| event.is("Literal") && matches!(event.get("value"), Value::Text(..)))?;
    if !LISTENERS.contains(&name_of(callee.node("property")).unwrap_or_default().as_str()) {
        return None;
    }
    Some(Listener {
        event: event.text("value")?.into_owned(),
        handler: arguments.get(1).copied().flatten(),
        receiver: callee.node("object")?,
    })
}

fn is_child_call(node: Option<Node>, bindings: &ModuleBindings) -> bool {
    let call = node.map(unwrapped).filter(|call| call.is("CallExpression"));
    call.and_then(|call| call.node("callee"))
        .and_then(|callee| imported_callee_name(callee, bindings))
        .is_some_and(|name| CHILD_CALLS.contains(&name.as_str()))
}

pub fn child_of<'v>(env: Env<'_, '_, 'v>, receiver: Node<'v>, bindings: &ModuleBindings) -> Option<Child<'v>> {
    let node = unwrapped(receiver);
    if is_child_call(Some(node), bindings) {
        return Some(Child { node, text: None });
    }
    if !node.is("Identifier") {
        return None;
    }
    let declarator = env.first_def(node)?.node;
    (declarator.is("VariableDeclarator") && is_child_call(declarator.node("init"), bindings)).then(|| Child {
        node: declarator,
        text: name_of(Some(node)),
    })
}

fn assigned_names(scope: Node) -> Vec<String> {
    descendants(scope)
        .into_iter()
        .filter_map(|node| {
            if node.is("AssignmentExpression") {
                return Some(name_of(node.node("left")).unwrap_or_default());
            }
            let callee = node
                .node("callee")
                .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
            let grows =
                ["push", "concat", "add"].contains(&name_of(callee.node("property")).unwrap_or_default().as_str());
            grows.then(|| name_of(callee.node("object")).unwrap_or_default())
        })
        .collect()
}

fn output_assignments(env: Env<'_, '_, '_>, node: Node, child: &str) -> Vec<String> {
    let prefix = format!("{child}.");
    if let Some(heard) = (node.is("CallExpression")).then(|| listener(node)).flatten() {
        let text = env.text(heard.receiver);
        if heard.event == "data"
            && OUTPUT_STREAMS.contains(&text.replacen(&prefix, "", 1).as_str())
            && text.starts_with(&prefix)
        {
            return heard.handler.map(assigned_names).unwrap_or_default();
        }
    }
    if node.is("ForOfStatement") {
        let right = node.node("right").map(|right| env.text(right)).unwrap_or_default();
        if OUTPUT_STREAMS.contains(&right.replacen(&prefix, "", 1).as_str()) {
            return node.node("body").map(assigned_names).unwrap_or_default();
        }
    }
    Vec::new()
}

pub fn collected_output(env: Env<'_, '_, '_>, scope: Node, child: &str) -> Vec<String> {
    let names = descendants(scope)
        .into_iter()
        .flat_map(|node| output_assignments(env, node, child));
    names.filter(|name| !name.is_empty()).collect()
}

pub fn uses_any(handler: Option<Node>, names: &[String]) -> bool {
    let Some(handler) = handler.filter(|_| !names.is_empty()) else {
        return false;
    };
    descendants(handler)
        .into_iter()
        .any(|node| node.is("Identifier") && node.name().is_some_and(|name| names.iter().any(|known| *known == name)))
}

pub fn awaits_inside(handler: Option<Node>) -> bool {
    let Some(handler) = handler.filter(|handler| is_function(*handler)) else {
        return false;
    };
    handler
        .node("body")
        .is_some_and(|body| descendants(body).into_iter().any(|node| node.is("AwaitExpression")))
}

pub fn listens_for(env: Env<'_, '_, '_>, scope: Node, child: &str, event: &str) -> bool {
    descendants(scope).into_iter().any(|node| {
        let heard = node.is("CallExpression").then(|| listener(node)).flatten();
        heard.is_some_and(|heard| heard.event == event && env.text(heard.receiver) == child)
    })
}

fn is_quiet(value: Node) -> bool {
    let parts = if value.is("ArrayExpression") {
        value.list("elements")
    } else {
        vec![Some(value)]
    };
    parts.into_iter().all(|part| {
        part.is_some_and(|part| {
            part.is("Literal")
                && part.text("value").is_some_and(|text| {
                    matches!(part.get("value"), Value::Text(..)) && QUIET_STDIO.contains(&text.as_ref())
                })
        })
    })
}

pub fn discards_output(child: &Child) -> bool {
    let node = if child.node.is("VariableDeclarator") {
        child.node.node("init")
    } else {
        Some(child.node)
    };
    let call = node.map(unwrapped).filter(|call| call.is("CallExpression"));
    let options = call.and_then(|call| call.list("arguments").last().copied().flatten());
    options
        .filter(|options| options.is("ObjectExpression"))
        .is_some_and(|options| {
            options.nodes("properties").into_iter().any(|property| {
                property.is("Property")
                    && name_of(property.node("key")).as_deref() == Some("stdio")
                    && property.node("value").is_some_and(is_quiet)
            })
        })
}

pub fn tests_signal(handler: Option<Node>) -> bool {
    let Some(handler) = handler.filter(|handler| is_function(*handler)) else {
        return false;
    };
    let Some(signal) = name_of(handler.list("params").get(1).copied().flatten()) else {
        return false;
    };
    handler.node("body").is_some_and(|body| {
        descendants(body)
            .into_iter()
            .any(|node| node.is("Identifier") && node.name().as_deref() == Some(signal.as_str()))
    })
}

pub fn defaults_exit_code(handler: Option<Node>) -> bool {
    let Some(handler) = handler.filter(|handler| is_function(*handler)) else {
        return false;
    };
    let Some(code) = handler
        .list("params")
        .first()
        .copied()
        .flatten()
        .filter(|code| code.is("Identifier"))
        .and_then(|code| code.name())
    else {
        return false;
    };
    let Some(body) = handler.node("body") else { return false };
    descendants(body).into_iter().any(|node| {
        let operator = node.text("operator");
        node.is("LogicalExpression")
            && matches!(operator.as_deref(), Some("??" | "||"))
            && node
                .node("left")
                .is_some_and(|left| left.is("Identifier") && left.name().as_deref() == Some(code.as_ref()))
            && node
                .node("right")
                .is_some_and(|right| right.is("Literal") && right.get("value") == Value::Number(0.0))
    })
}
