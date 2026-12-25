//! Which awaited calls ask a server for something that depends on the typed text.
use super::flow::{Values, mentions};
use super::runs::{function_behind, function_name};
use crate::typescript::rules::react::effects::{argument, callee_name};
use crate::typescript::rules::react::{enclosing_function, name_of, own_nodes, string_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

static SEARCHES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:search|find|query|lookup|suggest|autocomplete|geocode)").expect("pattern"));
static STOPS: LazyLock<Regex> = LazyLock::new(|| {
    let words = "abort|signal|controller|cancel|latest|newest|stale|outdated|mutex|semaphore|acquire|queue";
    Regex::new(&format!("(?i){words}")).expect("pattern")
});
static STORES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)cache|storage|store|map|db|params").expect("pattern"));
const UNRELATED: [&str; 3] = ["current", "files", "checked"];
const AXIOS: &str = "axios";

/// An assignment to something declared outside the function, such as a request number or a lock.
fn changes_outside(scopes: &Scopes, function: Node, node: Node) -> bool {
    let target = match node.kind() {
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        _ => None,
    };
    let mut root = target;
    while let Some(member) = root.filter(|root| root.is("MemberExpression")) {
        root = member.node("object");
    }
    let Some(root) = root.filter(|root| root.is("Identifier")) else {
        return false;
    };
    let variable = variable_of(scopes, root);
    !variable.is_some_and(|variable| scopes.defs(variable).iter().any(|each| function.contains(each.name)))
}

/// The function numbers, locks or cancels requests, keeps something in a ref, or reads a file or a box.
pub fn is_handled_elsewhere(scopes: &Scopes, function: Node) -> bool {
    function.descendants().into_iter().any(|node| {
        let named = node.name().filter(|_| node.is("Identifier"));
        changes_outside(scopes, function, node)
            || named.is_some_and(|name| STOPS.is_match(&name) || UNRELATED.contains(&&*name))
    })
}

fn writes(call: Node) -> bool {
    call.nodes("arguments")
        .iter()
        .flat_map(|argument| argument.descendants())
        .any(|node| {
            let is_method = node.is("Property") && name_of(node.node("key")).as_deref() == Some("method");
            is_method && node.node("value").and_then(string_of).as_deref() != Some("GET")
        })
}

fn is_address(node: Node) -> bool {
    node.descendants().into_iter().any(|each| {
        if let Value::Node(value) = each.get("value")
            && each.is("TemplateElement")
        {
            return each.view.at(value).text("raw").is_some_and(|text| text.contains('/'));
        }
        string_of(each).is_some_and(|text| text.contains('/'))
    })
}

fn is_unbound(scopes: &Scopes, name: Node) -> bool {
    variable_of(scopes, name).is_none_or(|variable| scopes.defs(variable).is_empty())
}

/// Options built somewhere else may carry a signal or a method.
fn hides_options(call: Node) -> bool {
    argument(call, 1).is_some_and(|options| {
        !options.is("ObjectExpression") || options.nodes("properties").iter().any(|each| each.is("SpreadElement"))
    })
}

fn is_request(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|_| !hides_options(call)) else {
        return false;
    };
    if callee.is("Identifier") {
        return callee
            .name()
            .is_some_and(|name| (name == "fetch" && is_unbound(scopes, callee)) || name == AXIOS);
    }
    if !callee.is("MemberExpression") || callee_name(callee).as_deref() != Some("get") {
        return false;
    }
    let owner = name_of(callee.node("object")).unwrap_or_default();
    let is_client = !owner.is_empty() && !STORES.is_match(&owner);
    owner == AXIOS || (is_client && argument(call, 0).is_some_and(is_address))
}

fn asks(scopes: &Scopes, function: Node, is_search: bool) -> bool {
    let calls = own_nodes(function).into_iter().filter(|node| node.is("CallExpression"));
    calls
        .filter(|call| is_request(scopes, *call))
        .any(|call| is_search || !writes(call))
}

fn is_search_function(call: Node) -> bool {
    enclosing_function(call)
        .and_then(function_name)
        .is_some_and(|name| SEARCHES.is_match(&name))
}

fn is_read(scopes: &Scopes, call: Node, name: &str) -> bool {
    if is_request(scopes, call) {
        return is_search_function(call) || !writes(call);
    }
    let function = call.node("callee").and_then(|callee| function_behind(scopes, callee));
    function.is_some_and(|function| {
        !is_handled_elsewhere(scopes, function) && asks(scopes, function, SEARCHES.is_match(name))
    })
}

/// The calls an `await` waits for: the awaited one, those it is chained on, and each in `Promise.all([...])`.
fn awaited_calls(node: Node) -> Vec<Node> {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return Vec::new();
    };
    let Some(owner) = callee.node("object").filter(|_| callee.is("MemberExpression")) else {
        return vec![node];
    };
    let list = argument(node, 0).filter(|list| list.is("ArrayExpression"));
    match list.filter(|_| name_of(Some(owner)).as_deref() == Some("Promise")) {
        Some(list) => list.nodes("elements").into_iter().flat_map(awaited_calls).collect(),
        None => [node].into_iter().chain(awaited_calls(owner)).collect(),
    }
}

/// The name of the request an `await` waits for, when what it asks depends on the text.
pub fn reader_of(scopes: &Scopes, node: Node, text: &Values) -> Option<String> {
    let waited = node.node("argument").filter(|_| node.is("AwaitExpression"))?;
    awaited_calls(waited).into_iter().find_map(|call| {
        let name = call.node("callee").and_then(callee_name)?;
        let asks_text = call
            .nodes("arguments")
            .iter()
            .any(|argument| mentions(scopes, *argument, text));
        (asks_text && is_read(scopes, call, &name)).then_some(name)
    })
}
