//! missing-playwright-await, no-element-handle, no-networkidle, no-page-pause and prefer-web-first-assertions of
//! eslint-plugin-playwright, with their default options.
mod awaits;
mod calls;
mod references;
mod web_first;

use super::Found;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value, View};

const HANDLE: &str = "playwright/no-element-handle";
const NETWORK_IDLE: &str = "playwright/no-networkidle";
const PAUSE: &str = "playwright/no-page-pause";

const RETRYING_ASSERTION: &str = "`await expect(page.getByRole(...)).toBeVisible()`";
const HANDLE_HINT: &str = " An element handle points at one DOM node and goes stale when the page renders again. Use a \
locator, which finds the element again on every action: `page.getByRole(...)`.";
const PAUSE_HINT: &str = " `page.pause()` stops the test for a debugger. Delete the call, and debug with \
`npx playwright test --debug` instead.";

const NETWORK_IDLE_METHODS: [&str; 7] = [
    "goBack",
    "goForward",
    "goto",
    "reload",
    "setContent",
    "waitForLoadState",
    "waitForURL",
];

pub fn check(view: &View, scopes: &Scopes, found: &mut Found) {
    let mut parsed = calls::Calls::new(view, scopes);
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        awaits::check(node, &mut parsed, found);
        if found.wants(HANDLE)
            && (is_page_method(node, &|name| name == "$") || is_page_method(node, &|name| name == "$$"))
        {
            let callee = node.node("callee").expect("a page method has a callee");
            found.report(HANDLE, callee, "Unexpected use of element handles.", HANDLE_HINT);
        }
        if found.wants(NETWORK_IDLE) {
            network_idle(node, found);
        }
        if found.wants(PAUSE) && is_page_method(node, &|name| name == "pause") {
            found.report(PAUSE, node, "Unexpected use of page.pause().", PAUSE_HINT);
        }
        web_first::check(node, &mut parsed, found);
    }
}

fn network_idle(call: Node, found: &mut Found) {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return;
    };
    let method = string_value(callee.node("property"));
    if !NETWORK_IDLE_METHODS.contains(&method.as_str()) {
        return;
    }
    let arguments = call.list("arguments");
    let idle = if method == "waitForLoadState" {
        arguments
            .first()
            .copied()
            .flatten()
            .filter(|argument| is_string_node(*argument, Some("networkidle")))
    } else if arguments.len() >= 2 {
        let options = arguments[1].filter(|options| options.is("ObjectExpression"));
        let properties = options.map(|options| options.nodes("properties")).unwrap_or_default();
        let values = properties
            .into_iter()
            .filter(|property| property.is("Property"))
            .filter_map(|property| property.node("value"));
        values
            .into_iter()
            .find(|value| is_string_node(*value, Some("networkidle")))
    } else {
        None
    };
    if let Some(idle) = idle {
        let hint = format!(
            " The page counts as idle after 500 ms without requests, which polling never reaches and a slow render \
passes too early. Wait for what the test needs instead: {RETRYING_ASSERTION}."
        );
        found.report(NETWORK_IDLE, idle, "Unexpected use of networkidle.", &hint);
    }
}

/// `getStringValue`: an identifier's name, a template's first raw text, a string literal's value, else empty.
pub fn string_value(node: Option<Node>) -> String {
    let Some(node) = node else { return String::new() };
    match node.kind() {
        "Identifier" => node.name().map(|name| name.into_owned()).unwrap_or_default(),
        "TemplateLiteral" => node
            .nodes("quasis")
            .first()
            .map(|quasi| raw(*quasi))
            .unwrap_or_default(),
        "Literal" if matches!(node.get("value"), Value::Text(..)) => {
            node.text("value").unwrap_or_default().into_owned()
        }
        _ => String::new(),
    }
}

fn raw(quasi: Node) -> String {
    match quasi.get("value") {
        Value::Node(index) => quasi.view.at(index).text("raw").unwrap_or_default().into_owned(),
        _ => String::new(),
    }
}

pub fn is_identifier(node: Option<Node>, name: Option<&str>) -> bool {
    node.is_some_and(|node| node.is("Identifier") && name.is_none_or(|name| node.name().as_deref() == Some(name)))
}

fn named(node: Option<Node>, test: &dyn Fn(&str) -> bool) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().is_some_and(|name| test(&name)))
}

/// `isStringNode`: a string literal, or a template without expressions, with the value when one is given.
pub fn is_string_node(node: Node, value: Option<&str>) -> bool {
    let literal = node.is("Literal") && matches!(node.get("value"), Value::Text(..));
    let template = node.is("TemplateLiteral") && node.nodes("quasis").len() == 1;
    (literal || template) && value.is_none_or(|value| string_value(Some(node)) == value)
}

pub fn is_supported_accessor(node: Node) -> bool {
    is_identifier(Some(node), None) || is_string_node(node, None)
}

/// `/(^(page|frame)|(Page|Frame)$)/`
fn page_or_frame(name: &str) -> bool {
    name.starts_with("page") || name.starts_with("frame") || name.ends_with("Page") || name.ends_with("Frame")
}

/// `/^(page|frame)/`
fn page_or_frame_prefix(name: &str) -> bool {
    name.starts_with("page") || name.starts_with("frame")
}

fn dig(node: Node) -> bool {
    match node.kind() {
        "MemberExpression" => node.node("property").is_some_and(dig),
        "CallExpression" => node.node("callee").is_some_and(dig),
        "Identifier" => named(Some(node), &page_or_frame),
        _ => false,
    }
}

/// `isPageMethod`: a call of a method so named on something named like a page or a frame.
pub fn is_page_method(call: Node, method: &dyn Fn(&str) -> bool) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    if !method(&string_value(callee.node("property"))) {
        return false;
    }
    let Some(object) = callee.node("object") else {
        return false;
    };
    if object.is("MemberExpression") {
        let this = object.node("object").is_some_and(|inner| inner.is("ThisExpression"));
        return named(
            object.node("property"),
            if this { &page_or_frame } else { &page_or_frame_prefix },
        );
    }
    dig(object)
}
