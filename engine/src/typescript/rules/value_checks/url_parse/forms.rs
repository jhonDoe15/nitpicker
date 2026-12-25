//! The shapes of `new URL(...)` and `decodeURI(...)` calls, and the text that cannot fail to parse.
use crate::typescript::rules::patterns::syntax::{resolve_constant, string_value};
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const MAX_PARTS: usize = 100;
const PARSED_MEMBERS: [&str; 3] = ["href", "url", "origin"];

fn name_is(node: Option<Node>, expected: &str) -> bool {
    node.and_then(|node| node.name()).as_deref() == Some(expected)
}

fn is_named_identifier(node: Option<Node>, expected: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && name_is(Some(node), expected))
}

pub fn unwrapped(node: Node) -> Node {
    unwrap(node, ASSERTION_FORMS)
}

pub fn is_url_constructor(node: Node) -> bool {
    is_named_identifier(Some(node), "URL")
        || (node.is("MemberExpression")
            && is_named_identifier(node.node("object"), "globalThis")
            && is_named_identifier(node.node("property"), "URL"))
}

fn without_parens(mut node: Node) -> Node {
    while node.is("TSParenthesizedType") {
        match node.node("typeAnnotation") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn is_url_typed(scopes: &Scopes, node: Node) -> bool {
    if !node.is("Identifier") {
        return false;
    }
    let Some(symbol) = scopes.declared_named(node) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    let [only] = definitions.as_slice() else { return false };
    let holder = if only.kind == DefKind::Variable {
        only.node.node("id")
    } else {
        Some(only.name)
    };
    let annotation = holder
        .and_then(|holder| holder.node("typeAnnotation"))
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(without_parens);
    annotation.is_some_and(|annotation| {
        annotation.is("TSTypeReference") && is_named_identifier(annotation.node("typeName"), "URL")
    })
}

pub fn global_call_name(node: Node) -> Option<String> {
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    if callee.is("MemberExpression")
        && is_named_identifier(callee.node("object"), "globalThis")
        && !callee.flag("computed")
    {
        return callee
            .node("property")
            .and_then(|property| property.name())
            .map(|name| name.into_owned());
    }
    None
}

pub fn is_decoder(node: Node) -> bool {
    matches!(
        global_call_name(node).as_deref(),
        Some("decodeURI" | "decodeURIComponent")
    )
}

pub fn is_encoded(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("CallExpression")
        && matches!(
            global_call_name(value).as_deref(),
            Some("encodeURI" | "encodeURIComponent")
        )
}

pub fn is_can_parse(node: Node) -> bool {
    node.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression")
            && is_named_identifier(callee.node("object"), "URL")
            && !callee.flag("computed")
            && name_is(callee.node("property"), "canParse")
    })
}

fn text_parts<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let value = resolve_constant(scopes, node);
    if string_value(Some(value)).is_some() {
        return Some(Vec::new());
    }
    if value.is("BinaryExpression") && value.text("operator").as_deref() == Some("+") {
        return Some(value.node("left").into_iter().chain(value.node("right")).collect());
    }
    value.is("TemplateLiteral").then(|| value.nodes("expressions"))
}

pub fn is_constant_text<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let Some(parts) = text_parts(scopes, pending[index]) else {
            return false;
        };
        if pending.len() > MAX_PARTS {
            return false;
        }
        pending.extend(parts);
        index += 1;
    }
    true
}

fn is_parsed_member(node: Node) -> bool {
    node.is("MemberExpression")
        && !node.flag("computed")
        && node.node("property").is_some_and(|property| {
            property.is("Identifier")
                && property
                    .name()
                    .is_some_and(|name| PARSED_MEMBERS.contains(&name.as_ref()))
        })
}

fn is_url_value<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let value = unwrapped(node);
    let resolved = resolve_constant(scopes, value);
    is_parsed_member(value)
        || is_url_typed(scopes, value)
        || (resolved.is("NewExpression") && resolved.node("callee").is_some_and(is_url_constructor))
}

pub fn is_safe_text<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    is_constant_text(scopes, node) || is_url_value(scopes, node)
}

fn is_import_meta_url(node: Node) -> bool {
    node.is("MemberExpression")
        && node
            .node("object")
            .is_some_and(|object| object.is("MetaProperty") && name_is(object.node("meta"), "import"))
        && name_is(node.node("property"), "url")
}

pub fn is_module_base<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> bool {
    let mut chain = vec![node];
    let mut index = 0;
    while index < chain.len() {
        let value = chain[index].map(|current| resolve_constant(scopes, current));
        index += 1;
        let Some(value) = value else { continue };
        if is_import_meta_url(value) {
            return true;
        }
        if value.is("NewExpression") && value.node("callee").is_some_and(is_url_constructor) && chain.len() < MAX_PARTS
        {
            chain.push(value.list("arguments").get(1).copied().flatten());
        }
    }
    false
}
