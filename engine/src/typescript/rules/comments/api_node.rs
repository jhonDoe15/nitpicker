//! `publicApiNode` and `declaredName` of `doc-comment-content`: the exported declaration, or member of an exported
//! type alias, that starts at the token after a comment, and the name it declares.
use crate::typescript::rules::support::view::{Node, Value, View};
use crate::typescript::strings::is_space;
use oxc_ast::Comment;
use std::collections::HashMap;

const EXPORTS: [&str; 2] = ["ExportNamedDeclaration", "ExportDefaultDeclaration"];
const TYPE_DECLARATIONS: [&str; 4] = [
    "ClassDeclaration",
    "TSInterfaceDeclaration",
    "TSTypeAliasDeclaration",
    "TSEnumDeclaration",
];
const MEMBERS: [&str; 2] = ["TSPropertySignature", "TSMethodSignature"];

/// Where the first token after `end` starts, skipping white space and the other comments.
pub fn token_after(text: &str, comments: &[Comment], end: u32) -> Option<u32> {
    let mut at = end as usize;
    let mut next = comments.partition_point(|comment| comment.span.start < end);
    loop {
        let skipped = text[at..]
            .find(|character: char| !is_space(character))
            .map_or(text.len(), |offset| at + offset);
        at = skipped;
        while next < comments.len() && (comments[next].span.start as usize) < at {
            next += 1;
        }
        match comments.get(next) {
            Some(comment) if comment.span.start as usize == at => {
                at = comment.span.end as usize;
                next += 1;
            }
            _ => break,
        }
    }
    (at < text.len()).then_some(at as u32)
}

fn is_member(node: Node) -> bool {
    MEMBERS.contains(&node.kind())
}

fn exported_type_member(node: Node) -> bool {
    let Some(literal) = node.parent().filter(|_| is_member(node)) else {
        return false;
    };
    let Some(alias) = literal.parent() else { return false };
    literal.is("TSTypeLiteral")
        && alias.is("TSTypeAliasDeclaration")
        && alias.parent().is_some_and(|holder| EXPORTS.contains(&holder.kind()))
}

/// The outermost node that starts at each offset, as `getNodeByRangeIndex` and its ancestors find it.
pub fn starts(view: &View) -> HashMap<u32, u32> {
    let mut outermost: HashMap<u32, u32> = HashMap::new();
    for node in view
        .nodes()
        .filter(|node| node.end() > node.start() && !node.is("Program"))
    {
        outermost.entry(node.start()).or_insert(node.index);
    }
    outermost
}

pub fn public_api_node<'v>(view: &'v View, starts: &HashMap<u32, u32>, start: u32) -> Option<Node<'v>> {
    let node = view.at(*starts.get(&start)?);
    (EXPORTS.contains(&node.kind()) || exported_type_member(node)).then_some(node)
}

fn key_name(key: Option<Node>) -> Option<String> {
    let key = key?;
    if key.is("Identifier") {
        return key.name().map(|name| name.into_owned());
    }
    (key.is("Literal") && matches!(key.get("value"), Value::Text(..)))
        .then(|| key.text("value").map(|value| value.into_owned()))
        .flatten()
}

pub fn declared_name(node: Node) -> Option<String> {
    if is_member(node) {
        return key_name(node.node("key"));
    }
    let declaration = node.node("declaration")?;
    if !declaration.is("VariableDeclaration") {
        return declaration
            .node("id")
            .filter(|id| id.has("name"))
            .and_then(|id| id.name())
            .map(|name| name.into_owned());
    }
    match declaration.nodes("declarations").as_slice() {
        [declarator] => declarator
            .node("id")
            .filter(|id| id.is("Identifier"))
            .and_then(|id| id.name())
            .map(|name| name.into_owned()),
        _ => None,
    }
}

pub fn is_type_declaration(node: Node) -> bool {
    EXPORTS.contains(&node.kind())
        && node
            .node("declaration")
            .is_some_and(|declaration| TYPE_DECLARATIONS.contains(&declaration.kind()))
}
