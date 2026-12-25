//! `react-no-eager-initial-value`: state, ref and store initial values built on every render.
use crate::typescript::rules::Context;
use crate::typescript::rules::react::names::{function_label, is_server_file, unwrapped};
use crate::typescript::rules::react::{hook_name, is_function, name_of};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "react-no-eager-initial-value";
const STATE_HOOKS: [&str; 2] = ["useState", "useRef"];
const CHEAP_CALLS: [&str; 9] = [
    "Boolean",
    "String",
    "Number",
    "BigInt",
    "Symbol",
    "parseInt",
    "parseFloat",
    "createSearchParams",
    "createRef",
];
const CHEAP_CONSTRUCTORS: [&str; 17] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Date",
    "Array",
    "Object",
    "RegExp",
    "Error",
    "Value",
    "ValueXY",
    "AbortController",
    "Promise",
    "URLSearchParams",
    "Headers",
    "FormData",
    "EventTarget",
];
const CHEAP_NAMESPACES: [&str; 6] = ["Math", "Number", "Array", "Object", "Date", "performance"];
const STORAGE_OWNERS: [&str; 2] = ["localStorage", "sessionStorage"];
const EXPENSIVE_PREFIXES: [&str; 14] = [
    "parse",
    "compute",
    "calculate",
    "build",
    "create",
    "generate",
    "load",
    "read",
    "decode",
    "deserialize",
    "clone",
    "structuredClone",
    "init",
    "make",
];
const EXPENSIVE_WHOLE: &str = "randomUUID";
const STATEFUL_FACTORIES: [&str; 5] = [
    "createBrowserRouter",
    "createMemoryRouter",
    "createHashRouter",
    "createStore",
    "configureStore",
];
const CONDITIONALS: [&str; 3] = ["IfStatement", "ConditionalExpression", "LogicalExpression"];

static HOOK_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^use[A-Z0-9]").expect("pattern"));
static COMPONENT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[A-Z]|use[A-Z0-9])").expect("pattern"));

fn is_state_hook(hook: Option<&str>) -> bool {
    hook.is_some_and(|hook| STATE_HOOKS.contains(&hook))
}

/// `calleeParts`: the plain object name and the called name.
fn callee_parts(callee: Node) -> (Option<String>, Option<String>) {
    let target = unwrapped(callee);
    if target.is("Identifier") {
        return (None, name_of(Some(target)));
    }
    if target.is("MemberExpression") && !target.flag("computed") {
        let object = target.node("object").filter(|object| object.is("Identifier"));
        let owner = object.and_then(|object| name_of(Some(object)));
        return (owner, name_of(target.node("property")));
    }
    (None, None)
}

/// `expensiveName`: a work verb followed by anything but a lowercase letter.
fn is_expensive_name(name: &str) -> bool {
    let ends = |rest: &str| !rest.chars().next().is_some_and(|next| next.is_ascii_lowercase());
    EXPENSIVE_PREFIXES
        .iter()
        .any(|prefix| name.strip_prefix(prefix).is_some_and(ends))
        || name.strip_prefix(EXPENSIVE_WHOLE).is_some_and(ends)
}

fn is_expensive(call: Node) -> bool {
    let Some((owner, Some(name))) = call.node("callee").map(callee_parts) else {
        return false;
    };
    if call.is("NewExpression") {
        return !CHEAP_CONSTRUCTORS.contains(&name.as_str());
    }
    let owner = owner.unwrap_or_default();
    if CHEAP_CALLS.contains(&name.as_str()) || HOOK_CALL.is_match(&name) || CHEAP_NAMESPACES.contains(&owner.as_str()) {
        return false;
    }
    is_expensive_name(&name) || STORAGE_OWNERS.contains(&owner.as_str())
}

fn has_eager_argument(call: Node) -> bool {
    let Some(argument) = call.list("arguments").first().copied().flatten() else {
        return false;
    };
    let value = unwrapped(argument);
    (value.is("CallExpression") || value.is("NewExpression")) && is_expensive(value)
}

fn is_body_level(node: Node, filename: &str) -> bool {
    let Some(owner) = node.ancestors().find(|ancestor| is_function(*ancestor)) else {
        return false;
    };
    if !function_label(owner).is_some_and(|label| COMPONENT_NAME.is_match(&label)) {
        return false;
    }
    if owner.flag("async") || is_server_file(filename) {
        return false;
    }
    !node
        .ancestors()
        .take_while(|ancestor| *ancestor != owner)
        .any(|ancestor| CONDITIONALS.contains(&ancestor.kind()))
}

fn parent_hook(context: &Context, node: Node) -> Option<String> {
    let (_, scopes) = context.estree?;
    let parent = node.parent().filter(|parent| parent.is("CallExpression"))?;
    hook_name(scopes, parent.node("callee")?)
}

fn recreated(context: &mut Context, node: Node, name: &str) {
    let message = format!(
        "`{name}` runs on every render of this component and the result is thrown away or replaces the last one. \
         Create it once: `useState(() => {name}(...))[0]`, `useMemo`, or at module level."
    );
    context.report_range(RULE, node.start(), Some(node.end()), message);
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let filename = context.file.path;
    for node in view.nodes() {
        if node.is("CallExpression") {
            let hook = node.node("callee").and_then(|callee| hook_name(scopes, callee));
            if is_state_hook(hook.as_deref()) && has_eager_argument(node) {
                let hook = hook.unwrap_or_default();
                let message = format!(
                    "`{hook}` uses only its first value, but this argument is built on every render and thrown away \
                     after the first. Pass a function (`useState(() => ...)`) or create it lazily \
                     (`useRef<T | null>(null)`, fill it on first use)."
                );
                context.report_range(RULE, node.start(), Some(node.end()), message);
                continue;
            }
            let name = node.node("callee").and_then(|callee| callee_parts(callee).1);
            let factory = name.filter(|name| STATEFUL_FACTORIES.contains(&name.as_str()));
            if let Some(name) = factory
                && !is_state_hook(parent_hook(context, node).as_deref())
                && is_body_level(node, filename)
            {
                recreated(context, node, &name);
            }
        } else if node.is("NewExpression") {
            let name = node.node("callee").and_then(|callee| callee_parts(callee).1);
            if name.as_deref() == Some("QueryClient")
                && !is_state_hook(parent_hook(context, node).as_deref())
                && is_body_level(node, filename)
            {
                recreated(context, node, "new QueryClient");
            }
        }
    }
}
