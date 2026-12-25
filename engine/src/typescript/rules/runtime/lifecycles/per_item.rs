//! Ported from `shared/per-item.mts`: the method around a node when it runs once per event or item.
use super::close::function_name;
use super::scopes::{
    all_nodes, callee_property, enclosing_method, inside_loop, is_constructor_function, is_function, nearest_class,
    nearest_function,
};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::is_called;
use crate::typescript::rules::support::view::Node;

const SUBSCRIBERS: &[&str] = &[
    "on",
    "once",
    "addListener",
    "prependListener",
    "addEventListener",
    "subscribe",
];
const ONE_TIME: &[&str] = &[
    "init",
    "setup",
    "activate",
    "register",
    "create",
    "mount",
    "connect",
    "bootstrap",
    "start",
    "configure",
    "install",
    "build",
    "ngoninit",
    "componentdidmount",
    "firstupdated",
    "oninit",
];

pub struct PerItemMethod<'v> {
    pub method: Node<'v>,
    pub name: String,
}

/// `/^(on|handle)[A-Z]/u`.
fn is_handler_name(name: &str) -> bool {
    ["on", "handle"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase())
    })
}

/// `/^(on|once|...|on[A-Z]\w*)$/u`.
fn is_subscriber(name: &str) -> bool {
    SUBSCRIBERS.contains(&name)
        || name.strip_prefix("on").is_some_and(|rest| {
            rest.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// A character as a case-insensitive Unicode match folds it.
fn folded(character: char) -> char {
    match character {
        '\u{17f}' => 's',
        '\u{212a}' => 'k',
        other => other.to_ascii_lowercase(),
    }
}

pub fn is_one_time_name(name: &str) -> bool {
    let name: String = name.chars().map(folded).collect();
    ONE_TIME.iter().any(|prefix| name.starts_with(prefix))
}

fn this_references<'v>(class_body: Node<'v>, name: &str) -> Vec<Node<'v>> {
    all_nodes(class_body)
        .into_iter()
        .filter(|node| {
            node.is("MemberExpression")
                && node.node("object").is_some_and(|object| object.is("ThisExpression"))
                && name_of(node.node("property")).as_deref() == Some(name)
        })
        .collect()
}

fn given_to_subscriber(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("CallExpression")
            && parent.nodes("arguments").contains(&node)
            && is_subscriber(&callee_property(parent).unwrap_or_default())
    })
}

fn bound_form(reference: Node) -> Node {
    let bound = reference.parent().filter(|parent| {
        parent.is("MemberExpression")
            && parent.node("object") == Some(reference)
            && name_of(parent.node("property")).as_deref() == Some("bind")
            && parent.parent().is_some_and(|call| call.is("CallExpression"))
    });
    bound.and_then(|parent| parent.parent()).unwrap_or(reference)
}

fn called_per_item(reference: Node) -> bool {
    if reference
        .ancestors()
        .any(|ancestor| is_function(ancestor) && given_to_subscriber(ancestor))
    {
        return true;
    }
    enclosing_method(reference).is_some_and(|caller| !is_constructor_function(caller) && inside_loop(reference, caller))
}

fn used_per_item(class_body: Node, name: &str) -> bool {
    this_references(class_body, name).into_iter().any(|reference| {
        if is_called(reference) {
            called_per_item(reference)
        } else {
            given_to_subscriber(bound_form(reference))
        }
    })
}

fn runs_only_on_init(class_body: Node, name: &str) -> bool {
    let references = this_references(class_body, name);
    !references.is_empty()
        && references
            .into_iter()
            .all(|reference| is_called(reference) && nearest_function(reference).is_none_or(is_constructor_function))
}

fn is_accessor(method: Node) -> bool {
    method.parent().is_some_and(|parent| {
        parent.is("MethodDefinition") && matches!(parent.text("kind").as_deref(), Some("get" | "set"))
    })
}

pub fn per_item_method(node: Node<'_>) -> Option<PerItemMethod<'_>> {
    let method = enclosing_method(node)?;
    let name = function_name(method)?;
    let class_body = nearest_class(node)?;
    if is_constructor_function(method)
        || is_accessor(method)
        || is_one_time_name(&name)
        || runs_only_on_init(class_body, &name)
    {
        return None;
    }
    let per_item = is_handler_name(&name) || inside_loop(node, method) || used_per_item(class_body, &name);
    per_item.then_some(PerItemMethod { method, name })
}
