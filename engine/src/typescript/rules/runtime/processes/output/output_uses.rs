//! `output-uses.mts`: how the output of a child process is read, and whether it is parsed whole.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::outer::{outer_text, outer_value};
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const OUTPUT_MEMBERS: [&str; 3] = ["stdout", "output", "all"];
const MAX_USES: usize = 64;

/// `OutputShape`: a text, or a result with the output in fields.
#[derive(Clone, Copy, PartialEq)]
pub enum OutputShape {
    Text,
    Result,
}

/// What a call's output comes to: whether it is read, and whether the whole text is parsed.
pub struct Reads {
    pub read: bool,
    pub parsed: bool,
}

fn member_of(node: Node) -> Option<String> {
    let parent = node
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))?;
    name_of(parent.node("property"))
}

fn is_json_parse_argument(node: Node) -> bool {
    let Some(parent) = node.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let callee = parent.node("callee").filter(|callee| callee.is("MemberExpression"));
    parent.nodes("arguments").first() == Some(&node)
        && callee.is_some_and(|callee| {
            name_of(callee.node("object")).as_deref() == Some("JSON")
                && name_of(callee.node("property")).as_deref() == Some("parse")
        })
}

pub fn read_uses<'v>(env: Env<'_, '_, 'v>, id: Node<'v>) -> Vec<Node<'v>> {
    let Some(name) = id.name() else { return Vec::new() };
    let reads = references_of(env, id, &name)
        .into_iter()
        .filter(|reference| reference.read || reference.as_type);
    reads.map(|reference| outer_value(reference.identifier)).collect()
}

fn declared_name(node: Node) -> Option<Node> {
    let declarator = node
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(node))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

fn held_uses<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    declared_name(node).map(|id| read_uses(env, id))
}

/// `textParsedWhole`: the text, or a use of a variable that holds it, is passed to `JSON.parse` or split.
pub fn text_parsed_whole<'v>(env: Env<'_, '_, 'v>, start: Node<'v>) -> bool {
    let mut pending = vec![start];
    let mut index = 0;
    while index < pending.len() {
        let mut text = pending[index];
        index += 1;
        while let Some(outer) = outer_text(text) {
            text = outer;
        }
        if is_json_parse_argument(text) || member_of(text).as_deref() == Some("split") {
            return true;
        }
        let room = MAX_USES.saturating_sub(pending.len());
        pending.extend(held_uses(env, text).unwrap_or_default().into_iter().take(room));
    }
    false
}

fn destructured_outputs<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let pattern = node
        .parent()
        .filter(|parent| parent.is("VariableDeclarator"))?
        .node("id")
        .filter(|id| id.is("ObjectPattern"))?;
    let names = pattern.nodes("properties").into_iter().filter_map(|property| {
        let value = property.node("value").filter(|value| value.is("Identifier"))?;
        let named = property.is("Property")
            && name_of(property.node("key")).is_some_and(|name| OUTPUT_MEMBERS.contains(&name.as_str()));
        named.then_some(value)
    });
    Some(names.flat_map(|id| read_uses(env, id)).collect())
}

fn is_output_member(node: Node) -> bool {
    member_of(node).is_some_and(|name| OUTPUT_MEMBERS.contains(&name.as_str()))
}

fn result_outputs<'v>(env: Env<'_, '_, 'v>, value: Node<'v>) -> Vec<Node<'v>> {
    let mut outputs = Vec::new();
    if is_output_member(value) {
        outputs.push(outer_value(value.parent().unwrap_or(value)));
    }
    for used in held_uses(env, value).unwrap_or_default() {
        if is_output_member(used) {
            outputs.push(outer_value(used.parent().unwrap_or(used)));
        }
    }
    outputs
}

/// `outputReads`.
pub fn output_reads<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, shape: OutputShape) -> Reads {
    let value = outer_value(call);
    if value.parent().is_some_and(|parent| parent.is("ExpressionStatement")) {
        return Reads {
            read: false,
            parsed: false,
        };
    }
    if shape == OutputShape::Text {
        return Reads {
            read: true,
            parsed: text_parsed_whole(env, value),
        };
    }
    let outputs = destructured_outputs(env, value).unwrap_or_else(|| result_outputs(env, value));
    Reads {
        read: !outputs.is_empty(),
        parsed: outputs.into_iter().any(|output| text_parsed_whole(env, output)),
    }
}
