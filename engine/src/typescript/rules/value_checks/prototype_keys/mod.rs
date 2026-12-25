//! `no-prototype-key-access`: merges written by input keys and `in` lookups on plain objects. Ported from
//! `no-prototype-key-access.mts`.
mod guards;
mod lookups;
mod loops;

use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, is_function, unwrap};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use loops::{KeyLoop, loop_of, name_is};
use oxc_span::Span;
use std::borrow::Cow;

const RULE: &str = "no-prototype-key-access";
const WRITE_MESSAGE: &str = "This loop writes `target[key]` for every input key, so `__proto__`, `constructor` or `prototype` reaches `Object.prototype`. Skip those keys, check `Object.hasOwn(target, key)`, or merge into a `Map` or an `Object.create(null)` object.";
const LOOKUP_MESSAGE: &str = "This `in` check on a plain object also matches inherited members such as `constructor`. Use `Object.hasOwn(table, key)`, a `Map`, or an `Object.create(null)` table.";

fn is_merge_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["merge", "extend", "defaults", "assign"]
        .iter()
        .any(|part| lower.contains(part))
}

fn is_keyed(node: Node, key: &str) -> bool {
    node.is("MemberExpression")
        && node.flag("computed")
        && node.node("property").is_some_and(|property| {
            let property = unwrap(property, ASSERTION_FORMS);
            property.is("Identifier") && name_is(Some(property), key)
        })
}

fn is_null_prototype<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let value = resolve_constant(scopes, node);
    let Some(callee) = value
        .node("callee")
        .filter(|callee| value.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    name_is(callee.node("property"), "create") && name_is(callee.node("object"), "Object")
}

fn is_read(node: Node) -> bool {
    !node
        .parent()
        .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(node))
}

fn enclosing_name(node: Node) -> Option<String> {
    let owner = node.ancestors().find(|ancestor| is_function(*ancestor))?;
    if owner.is("FunctionDeclaration") {
        return owner.node("id").and_then(|id| id.name()).map(Cow::into_owned);
    }
    let holder = owner.parent().filter(|holder| holder.is("VariableDeclarator"))?;
    holder.node("id").and_then(|id| id.name()).map(Cow::into_owned)
}

fn is_merge_call(node: Node, body: Node) -> bool {
    let Some(call) = node.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if !call.nodes("arguments").contains(&node) {
        return false;
    }
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let named = if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    };
    let Some(name) = named.and_then(|named| named.name()) else {
        return false;
    };
    is_merge_name(&name) || enclosing_name(body).is_some_and(|enclosing| enclosing == name.as_ref())
}

fn polluting_write<'v>(
    scopes: &Scopes<'_, 'v>,
    text_of: &dyn Fn(Node) -> String,
    found: &KeyLoop<'v>,
) -> Option<Node<'v>> {
    let source_text = found.source.map(text_of);
    let nodes = found.body.descendants();
    let merges: Vec<String> = nodes
        .iter()
        .filter(|node| is_keyed(**node, &found.key) && is_read(**node) && is_merge_call(**node, found.body))
        .filter_map(|node| node.node("object").map(text_of))
        .collect();
    for node in nodes {
        let target = node
            .node("left")
            .filter(|left| node.is("AssignmentExpression") && is_keyed(*left, &found.key));
        let Some(owner) = target.and_then(|target| target.node("object")) else {
            continue;
        };
        if is_null_prototype(scopes, owner) {
            continue;
        }
        let text = text_of(owner);
        if source_text.as_deref() != Some(text.as_str()) && merges.contains(&text) {
            return if guards::guards_target(found.body, &text, &found.key, text_of) {
                None
            } else {
                Some(node)
            };
        }
    }
    None
}

pub fn no_prototype_key_access(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text_of = |node: Node| context.text(Span::new(node.start(), node.end())).to_string();
    let mut found: Vec<(u32, u32, &str)> = Vec::new();
    for node in view.nodes() {
        if node.is("BinaryExpression") {
            if lookups::in_lookup(scopes, node) {
                found.push((node.start(), node.end(), LOOKUP_MESSAGE));
            }
        } else if let Some(write) = loop_of(node).and_then(|each| polluting_write(scopes, &text_of, &each)) {
            found.push((write.start(), write.end(), WRITE_MESSAGE));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message.to_string());
    }
}
