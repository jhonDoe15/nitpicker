//! What a rule finds in the uses of a chunk: text collected one chunk at a time, a chunk decoded on its own, a
//! chunk searched for a match.
use super::chunk_sources::Chunk;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::{ASSERTIONS, holds, is_identifier, unwrap};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::Node;

const MATCHERS: [&str; 6] = ["includes", "indexOf", "startsWith", "endsWith", "match", "search"];
const PLAIN_SEARCHES: [&str; 4] = ["includes", "indexOf", "startsWith", "endsWith"];
const ASCII_SAFE_ENCODINGS: [&str; 5] = ["utf8", "utf-8", "ascii", "latin1", "binary"];

pub enum Kind {
    Collected(String),
    Decoded,
    Matched(String),
}

pub struct Use {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
}

fn is_text_call(call: Node, chunk: Node) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    let arguments = call.nodes("arguments");
    if callee.is("Identifier") {
        return callee.name().is_some_and(|name| name == "String") && arguments.first() == Some(&chunk);
    }
    let decodes = callee.is("MemberExpression")
        && callee.node("object") == Some(chunk)
        && is_identifier(callee.node("property"), "toString");
    let text = arguments.first().is_none_or(|encoding| {
        encoding.is("Literal")
            && encoding
                .text("value")
                .is_some_and(|value| value == "utf8" || value == "utf-8")
    });
    decodes && text
}

fn as_text(identifier: Node) -> Node {
    let Some(parent) = identifier.parent() else {
        return identifier;
    };
    let call = if parent.is("MemberExpression") {
        parent.parent()
    } else {
        Some(parent)
    };
    match call {
        Some(call) if call.is("CallExpression") && is_text_call(call, identifier) => call,
        _ => identifier,
    }
}

fn is_definition_name(scopes: &Scopes, symbol: oxc_semantic::SymbolId, identifier: Node) -> bool {
    scopes
        .defs(symbol)
        .iter()
        .any(|definition| definition.name == identifier)
}

fn text_nodes<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Vec<Node<'v>> {
    let text = as_text(identifier);
    let declarator = text.parent().filter(|declarator| declarator.is("VariableDeclarator"));
    let alias = declarator
        .filter(|declarator| text != identifier && declarator.node("init") == Some(text))
        .and_then(|declarator| declarator.node("id").filter(|id| id.is("Identifier")))
        .and_then(|id| scopes.variable_named(id));
    let mut found = vec![text];
    if let Some(alias) = alias {
        found.extend(
            scopes
                .references(alias)
                .into_iter()
                .map(|reference| reference.identifier)
                .filter(|found| !is_definition_name(scopes, alias, *found)),
        );
    }
    found
}

fn target_name(context: &Context, scopes: &Scopes, target: Node, inside: Node) -> Option<String> {
    if target.is("MemberExpression") {
        return Some(context.file.slice(target.start(), target.end()).to_string());
    }
    if !target.is("Identifier") {
        return None;
    }
    let name = target.name()?;
    let variable = scopes.variable_by_name(&name, inside.start())?;
    let declared_inside = scopes
        .defs(variable)
        .iter()
        .any(|definition| holds(inside, definition.name));
    (!declared_inside).then(|| name.into_owned())
}

fn has_operator(node: Node, kind: &str, operator: &str) -> bool {
    node.is(kind) && node.text("operator").is_some_and(|found| found == operator)
}

/// `appendOf`: the assignment that adds the text to the end of its target, `out += text` or `out = out + text`.
fn append_of<'v>(context: &Context, text: Node<'v>) -> Option<Node<'v>> {
    let sum = text.parent().filter(|sum| sum.node("right") == Some(text))?;
    if has_operator(sum, "AssignmentExpression", "+=") {
        return Some(sum);
    }
    let assignment = sum.parent().filter(|parent| {
        has_operator(sum, "BinaryExpression", "+") && has_operator(*parent, "AssignmentExpression", "=")
    })?;
    let source = |side: Node<'v>| {
        let value = unwrap(side, ASSERTIONS);
        context.file.slice(value.start(), value.end())
    };
    (source(sum.node("left")?) == source(assignment.node("left")?)).then_some(assignment)
}

fn collected<'v>(context: &Context, scopes: &Scopes, text: Node<'v>, inside: Node) -> Option<(Node<'v>, String)> {
    let append = append_of(context, text)?;
    Some((
        append,
        target_name(context, scopes, unwrap(append.node("left")?, ASSERTIONS), inside)?,
    ))
}

fn has_stream_option(argument: Option<&Node>) -> bool {
    let Some(argument) = argument else { return false };
    !argument.is("ObjectExpression")
        || argument
            .nodes("properties")
            .iter()
            .any(|property| property.is("SpreadElement") || is_identifier(property.node("key"), "stream"))
}

fn matched_by(text: Node) -> Option<String> {
    let parent = text.parent()?;
    if parent.is("MemberExpression") && parent.node("object") == Some(text) {
        let property = parent.node("property").filter(|property| property.is("Identifier"))?;
        let method = property.name().filter(|method| MATCHERS.contains(&method.as_ref()));
        let called = parent
            .parent()
            .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(parent));
        if let Some(method) = method.filter(|_| called) {
            return Some(method.into_owned());
        }
    }
    let tested = parent.is("CallExpression")
        && parent.nodes("arguments").first() == Some(&text)
        && parent
            .node("callee")
            .is_some_and(|callee| callee.is("MemberExpression") && is_identifier(callee.node("property"), "test"));
    tested.then(|| "test".to_string())
}

fn searches_one_byte(scopes: &Scopes, call: Node, raw_chunk: bool) -> bool {
    if !call.is("CallExpression") {
        return false;
    }
    let mut values = call
        .nodes("arguments")
        .into_iter()
        .map(|argument| static_value(scopes, argument));
    let Some(Some(separator)) = values.next() else {
        return false;
    };
    let other_encoding =
        values.any(|value| matches!(value, Some(Js::Str(name)) if !ASCII_SAFE_ENCODINGS.contains(&name.as_str())));
    !other_encoding
        && match separator {
            Js::Num(byte) => raw_chunk && byte.fract() == 0.0 && (0.0..=255.0).contains(&byte),
            Js::Str(text) => text.len() == 1 && text.is_ascii(),
            _ => false,
        }
}

fn decode_call<'v>(identifier: Node<'v>, is_decoder: &mut dyn FnMut(Node) -> Option<bool>) -> Option<Option<Node<'v>>> {
    let Some(parent) = identifier.parent().filter(|parent| parent.is("CallExpression")) else {
        return Some(None);
    };
    let arguments = parent.nodes("arguments");
    let callee = parent
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && is_identifier(callee.node("property"), "decode"));
    let Some(callee) = callee.filter(|_| arguments.first() == Some(&identifier)) else {
        return Some(None);
    };
    if !is_decoder(callee.node("object")?)? || has_stream_option(arguments.get(1)) {
        return Some(None);
    }
    Some(Some(parent))
}

pub fn uses_of(
    context: &Context,
    scopes: &Scopes,
    chunk: &Chunk,
    is_decoder: &mut dyn FnMut(Node) -> Option<bool>,
) -> Option<Vec<Use>> {
    let mut found = Vec::new();
    for reference in scopes.references(chunk.variable) {
        let identifier = reference.identifier;
        if !identifier.is("Identifier")
            || is_definition_name(scopes, chunk.variable, identifier)
            || !holds(chunk.scope_node, identifier)
        {
            continue;
        }
        if let Some(call) = decode_call(identifier, is_decoder)? {
            found.push(Use {
                kind: Kind::Decoded,
                start: call.start(),
                end: call.end(),
            });
            continue;
        }
        for text in text_nodes(scopes, identifier) {
            let site = text.parent().unwrap_or(text);
            if let Some((append, target)) = collected(context, scopes, text, chunk.scope_node) {
                found.push(Use {
                    kind: Kind::Collected(target),
                    start: append.start(),
                    end: append.end(),
                });
            } else if let Some(method) = matched_by(text) {
                let plain = PLAIN_SEARCHES.contains(&method.as_str());
                if plain
                    && site
                        .parent()
                        .is_some_and(|call| searches_one_byte(scopes, call, text == identifier))
                {
                    continue;
                }
                found.push(Use {
                    kind: Kind::Matched(method),
                    start: site.start(),
                    end: site.end(),
                });
            }
        }
    }
    Some(found)
}
