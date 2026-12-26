//! `react-no-render-side-effect`: navigation, document listeners and title writes while rendering.
use crate::typescript::rules::Context;
use crate::typescript::rules::react::names::{
    function_label, is_component_name, is_hook_name, is_server_file, unwrapped,
};
use crate::typescript::rules::react::{defs_of, enclosing_function, name_of, own_nodes, string_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const RULE: &str = "react-no-render-side-effect";
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];
const ROUTER_HOOKS: [&str; 2] = ["useRouter", "useHistory"];
const ROUTER_PACKAGES: [&str; 9] = [
    "react-router",
    "react-router-dom",
    "react-router-native",
    "@remix-run/react",
    "@tanstack/react-router",
    "next/navigation",
    "next/router",
    "next/compat/router",
    "expo-router",
];
const ROUTER_METHODS: [&str; 4] = ["push", "replace", "back", "navigate"];

const NAVIGATION: &str = "navigates while the component renders, which may run more than once, so the router \
    ignores the call or repeats it. Navigate in the event handler or effect that causes it, or render a redirect \
    (`<Navigate to=\"...\" />`, `redirect()`).";
const LISTENER: &str = "adds one more listener on every render and none is removed. Add it in `useEffect` and \
    remove it in the cleanup, or read the value with `useSyncExternalStore`.";
const TITLE: &str = "`document.title` is assigned while the component renders, also for renders React throws away. \
    Set it in `useEffect`, or render `<title>` (React 19).";

#[derive(Clone, Copy, PartialEq)]
enum Effect {
    Navigation,
    Listener,
    Title,
}

fn called_name(node: Node) -> Option<String> {
    if !node.is("CallExpression") {
        return None;
    }
    let callee = unwrapped(node.node("callee")?);
    if callee.is("MemberExpression") {
        name_of(callee.node("property"))
    } else {
        name_of(Some(callee))
    }
}

fn router_hook(scopes: &Scopes, init: Node) -> Option<String> {
    let callee = init
        .node("callee")
        .filter(|callee| init.is("CallExpression") && callee.is("Identifier"))?;
    let definition = defs_of(scopes, callee)?.into_iter().next()?;
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    let source = declaration.node("source").and_then(string_of)?;
    let routed = definition.kind == DefKind::ImportBinding && ROUTER_PACKAGES.contains(&source.as_str());
    if routed && definition.node.is("ImportSpecifier") {
        name_of(definition.node.node("imported"))
    } else {
        None
    }
}

fn is_rendered(node: Node, function: Node) -> bool {
    let jsx = node.is("JSXElement") || node.is("JSXFragment");
    let block = function.node("body").is_some_and(|body| body.is("BlockStatement"));
    jsx && (!block || node.ancestors().any(|ancestor| ancestor.is("ReturnStatement")))
}

fn is_render_function(function: Node, filename: &str) -> bool {
    let label = function_label(function);
    if function.flag("async") || is_server_file(filename) {
        return false;
    }
    let Some(body) = function.node("body") else {
        return false;
    };
    if is_component_name(label.as_deref()) {
        return own_nodes(body).into_iter().any(|node| is_rendered(node, function));
    }
    is_hook_name(label.as_deref())
        && own_nodes(body)
            .into_iter()
            .any(|node| is_hook_name(called_name(node).as_deref()))
}

fn hook_result(scopes: &Scopes, identifier: Node, function: Node) -> Option<String> {
    let identifier = Some(identifier).filter(|identifier| identifier.is("Identifier"))?;
    let definition = defs_of(scopes, identifier)?.into_iter().next()?;
    if definition.kind != DefKind::Variable || enclosing_function(definition.node) != Some(function) {
        return None;
    }
    definition.node.node("id").filter(|id| id.is("Identifier"))?;
    router_hook(scopes, definition.node.node("init")?)
}

fn has_no_definition(scopes: &Scopes, identifier: Node) -> bool {
    defs_of(scopes, identifier).is_none_or(|definitions| definitions.is_empty())
}

fn is_page_document(scopes: &Scopes, node: Node) -> bool {
    if node.is("Identifier") {
        return node.name().as_deref() == Some("document") && has_no_definition(scopes, node);
    }
    let Some(object) = node.node("object").filter(|object| object.is("Identifier")) else {
        return false;
    };
    node.is("MemberExpression")
        && !node.flag("computed")
        && name_of(node.node("property")).as_deref() == Some("document")
        && object
            .name()
            .is_some_and(|name| GLOBAL_OBJECTS.contains(&name.as_ref()))
        && has_no_definition(scopes, object)
}

fn on_page_document(scopes: &Scopes, node: Node) -> bool {
    let mut pending = vec![node];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        if is_page_document(scopes, current) {
            return true;
        }
        if current.is("MemberExpression") && !current.flag("computed") {
            pending.extend(current.node("object"));
        }
    }
    false
}

fn call_effect(scopes: &Scopes, call: Node, function: Node) -> Option<Effect> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return (hook_result(scopes, callee, function).as_deref() == Some("useNavigate")).then_some(Effect::Navigation);
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let method = name_of(callee.node("property"))?;
    let object = callee.node("object")?;
    if method == "addEventListener" {
        return on_page_document(scopes, object).then_some(Effect::Listener);
    }
    let hook = hook_result(scopes, object, function);
    let routed = hook.as_deref().is_some_and(|hook| ROUTER_HOOKS.contains(&hook));
    (ROUTER_METHODS.contains(&method.as_str()) && routed).then_some(Effect::Navigation)
}

fn statement_expressions(expression: Node) -> Vec<Node> {
    let mut pending = vec![expression];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        match current.kind() {
            "LogicalExpression" => pending.extend(current.node("right")),
            "ConditionalExpression" => {
                pending.extend(current.node("consequent").into_iter().chain(current.node("alternate")));
            }
            "ChainExpression" => pending.extend(current.node("expression")),
            "UnaryExpression" if current.text("operator").as_deref() == Some("void") => {
                pending.extend(current.node("argument"));
            }
            _ => {}
        }
    }
    pending
}

fn effect_of(scopes: &Scopes, expression: Node, function: Node) -> Option<Effect> {
    if expression.is("CallExpression") {
        return call_effect(scopes, expression, function);
    }
    let assigned = expression.is("AssignmentExpression");
    let left = expression
        .node("left")
        .filter(|left| assigned && left.is("MemberExpression"))?;
    let is_title = !left.flag("computed")
        && name_of(left.node("property")).as_deref() == Some("title")
        && left
            .node("object")
            .is_some_and(|object| is_page_document(scopes, object));
    is_title.then_some(Effect::Title)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let (filename, text) = (context.file.path, context.file.text);
    let mut render: HashMap<u32, bool> = HashMap::new();
    for statement in view.nodes().filter(|node| node.is("ExpressionStatement")) {
        let Some(function) = enclosing_function(statement) else {
            continue;
        };
        let renders = *render
            .entry(function.start())
            .or_insert_with(|| is_render_function(function, filename));
        if !renders {
            continue;
        }
        let Some(expression) = statement.node("expression") else {
            continue;
        };
        for current in statement_expressions(expression) {
            let Some(effect) = effect_of(scopes, current, function) else {
                continue;
            };
            let call = || {
                let range = |callee: Node| callee.start() as usize..callee.end() as usize;
                let callee = current.node("callee").map_or("", |callee| &text[range(callee)]);
                format!("`{callee}(...)` ")
            };
            let message = match effect {
                Effect::Navigation => format!("{}{NAVIGATION}", call()),
                Effect::Listener => format!("{}{LISTENER}", call()),
                Effect::Title => TITLE.to_string(),
            };
            context.report_range(RULE, current.start(), Some(current.end()), message);
        }
    }
}
