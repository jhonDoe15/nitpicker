//! `no-case-mismatched-lookup`: a case-normalized key looked up in a collection that keeps its keys as written, or the
//! reverse. Ported from `no-case-mismatched-lookup.mts`.
use super::case_keys::{Casing, has_case, literal_keys, normalized_key};
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::unwrapped;
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_span::Span;

const RULE: &str = "no-case-mismatched-lookup";
const LOOKUPS: [&str; 5] = ["includes", "has", "get", "indexOf", "delete"];
const FILLS: [&str; 3] = ["add", "set", "push"];
const MAX_TEXT: usize = 40;

struct Call<'v> {
    receiver: Node<'v>,
    method: String,
    key: Node<'v>,
}

fn method_call(node: Node) -> Option<Call> {
    let callee = unwrapped(node.node("callee")?);
    let key = node
        .list("arguments")
        .into_iter()
        .next()
        .flatten()
        .filter(|key| !key.is("SpreadElement"))?;
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    Some(Call {
        receiver: callee.node("object")?,
        method: property.name()?.into_owned(),
        key,
    })
}

fn parameter_built<'v>(scopes: &Scopes<'_, 'v>, collection: Node<'v>) -> bool {
    if !collection.is("Identifier") {
        return false;
    }
    let definitions = defs(scopes, collection);
    let init = definitions
        .first()
        .filter(|definition| definition.node.is("VariableDeclarator"))
        .and_then(|definition| definition.node.node("init"));
    let source = init
        .filter(|init| init.is("NewExpression"))
        .and_then(|init| init.list("arguments").into_iter().next().flatten());
    let Some(source) = source.filter(|source| source.is("Identifier")) else {
        return false;
    };
    defs(scopes, source)
        .first()
        .is_some_and(|definition| definition.kind == DefKind::Parameter)
}

fn scope_root<'v>(node: Node<'v>, receiver: Node<'v>) -> Node<'v> {
    let member = receiver.is("MemberExpression");
    let owner = node.ancestors().find(|each| {
        if member {
            each.is("ClassBody")
        } else {
            is_function_node(*each)
        }
    });
    owner.or_else(|| node.ancestors().last()).unwrap_or(node)
}

fn filled_casing<'v>(text_of: &dyn Fn(Node) -> String, node: Node<'v>, call: &Call<'v>) -> Option<Casing> {
    let plain = call.key.is("Identifier") || call.key.is("MemberExpression");
    if !plain {
        return None;
    }
    let (key, receiver) = (text_of(call.key), text_of(call.receiver));
    for each in scope_root(node, call.receiver).descendants() {
        if !each.is("CallExpression") {
            continue;
        }
        let Some(fill) = method_call(each) else { continue };
        let Some(filled) = normalized_key(fill.key) else {
            continue;
        };
        if FILLS.contains(&fill.method.as_str()) && text_of(fill.receiver) == receiver && text_of(filled.inner) == key {
            return Some(filled.casing);
        }
    }
    None
}

fn short_text(text: &str) -> String {
    if text.chars().count() > MAX_TEXT {
        format!("{}...", text.chars().take(MAX_TEXT).collect::<String>())
    } else {
        text.to_string()
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text_of = |node: Node| context.text(Span::new(node.start(), node.end())).to_string();
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(call) = method_call(node) else { continue };
        if !LOOKUPS.contains(&call.method.as_str()) {
            continue;
        }
        let collection = short_text(&text_of(call.receiver));
        if let Some(normalized) = normalized_key(call.key) {
            let mismatch = literal_keys(scopes, call.receiver)
                .is_some_and(|keys| keys.iter().any(|value| has_case(value, normalized.casing)));
            if mismatch || parameter_built(scopes, call.receiver) {
                let casing = normalized.casing.word();
                let message = format!(
                    "The key is {casing}-cased but `{collection}` holds values in their original case, so a value that is not already {casing}-case never matches. Normalize both sides where the collection is built, or compare case-insensitively."
                );
                found.push((node.start(), node.end(), message));
            }
            continue;
        }
        if let Some(casing) = filled_casing(&text_of, node, &call) {
            let casing = casing.word();
            let key = short_text(&text_of(call.key));
            let message = format!(
                "`{collection}` is filled with the {casing}-cased `{key}` but looked up as written, so a value with other capitals misses. Normalize the key on both sides."
            );
            found.push((node.start(), node.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
