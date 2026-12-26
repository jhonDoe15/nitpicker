//! `retryNodes`: the nodes of a call that set a retry count.
use super::values::retry_values;
use crate::typescript::rules::runtime::processes::timeouts::keys::member_name;
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, root_name};
use crate::typescript::rules::test_quality::test_calls::chain_of;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const MOCHA_REGISTRATIONS: [&str; 16] = [
    "it",
    "test",
    "describe",
    "suite",
    "context",
    "specify",
    "before",
    "after",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
    "suiteSetup",
    "suiteTeardown",
    "setup",
    "teardown",
];
const TEST_FUNCTIONS: [&str; 4] = ["it", "test", "describe", "suite"];
const TEST_FACTORY_MEMBERS: [&str; 5] = ["each", "for", "runIf", "skipIf", "extend"];

static CONFIGURE_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^test\.describe(?:\.(?:serial|parallel|default))?\.configure$").expect("pattern"));

fn canonical(bindings: &ModuleBindings, name: Option<String>) -> Option<String> {
    name.map(|name| bindings.named.get(&name).cloned().unwrap_or(name))
}

fn member_path(callee: Node, bindings: &ModuleBindings) -> String {
    let links = chain_of(Some(callee), |link| {
        if link.is("MemberExpression") && member_name(link).is_some() {
            link.node("object")
        } else {
            None
        }
    });
    let Some(root) = links.last().filter(|root| root.is("Identifier")) else {
        return String::new();
    };
    let mut parts: Vec<String> = canonical(bindings, root.name().map(Cow::into_owned))
        .into_iter()
        .collect();
    parts.extend(
        links[..links.len() - 1]
            .iter()
            .rev()
            .map(|link| member_name(*link).unwrap_or_default()),
    );
    parts.join(".")
}

fn is_mocha_function_call(call: Node, bindings: &ModuleBindings) -> bool {
    let holder = call
        .ancestors()
        .find(|ancestor| ancestor.is("FunctionExpression") || ancestor.is("FunctionDeclaration"));
    let Some(holder) = holder.filter(|holder| holder.is("FunctionExpression")) else {
        return false;
    };
    let Some(registration) = holder.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let root = registration
        .node("callee")
        .and_then(root_name)
        .filter(|root| root != "this");
    registration.nodes("arguments").contains(&holder)
        && canonical(bindings, root).is_some_and(|root| MOCHA_REGISTRATIONS.contains(&root.as_str()))
}

fn is_this_retries(callee: Node) -> bool {
    let this = callee.node("object").is_some_and(|object| object.is("ThisExpression"));
    callee.is("MemberExpression") && this && member_name(callee).as_deref() == Some("retries")
}

fn is_test_registration(callee: Node, bindings: &ModuleBindings) -> bool {
    let root = root_name(callee).filter(|root| root != "this");
    if !canonical(bindings, root).is_some_and(|root| TEST_FUNCTIONS.contains(&root.as_str())) {
        return false;
    }
    !(callee.is("MemberExpression")
        && member_name(callee).is_some_and(|name| TEST_FACTORY_MEMBERS.contains(&name.as_str())))
}

pub fn retry_nodes<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>, bindings: &ModuleBindings) -> Vec<Node<'s>> {
    let Some(callee) = call.node("callee") else {
        return Vec::new();
    };
    let arguments = call.nodes("arguments");
    let path = member_path(callee, bindings);
    if path == "vi.setConfig" || CONFIGURE_PATH.is_match(&path) {
        return retry_values(scopes, arguments.first().copied());
    }
    if path == "jest.retryTimes" {
        return arguments.into_iter().take(1).collect();
    }
    if is_this_retries(callee) {
        return if is_mocha_function_call(call, bindings) {
            arguments.into_iter().take(1).collect()
        } else {
            Vec::new()
        };
    }
    if !is_test_registration(callee, bindings) {
        return Vec::new();
    }
    let options = arguments
        .into_iter()
        .skip(1)
        .filter(|argument| !is_function_node(*argument));
    options
        .flat_map(|argument| retry_values(scopes, Some(argument)))
        .collect()
}
