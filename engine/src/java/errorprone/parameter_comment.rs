//! ParameterComment: a comment that names a parameter but not in the `/* name= */` form.
use super::Context;
use super::comments::{Comment, Commented, find_comments, text_of_comment};
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::named_children;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

static TRAILING_EQUALS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*=\s*$").unwrap());

const MESSAGE: &str = "Non-standard parameter comment; prefer `/* paramName= */ arg`";

pub fn parameter_comment(context: &Context, node: Node) {
    let start = match node.tag() {
        "method_invocation" => node.child_by_field_name("name").map(|name| name.end_byte()),
        "object_creation_expression" => Some(node.start_byte()),
        "explicit_constructor_invocation" => {
            let keyword = node.child_by_field_name("constructor");
            keyword.map(|keyword| keyword.end_byte())
        }
        _ => return,
    };
    let (Some(start), Some(list)) = (start, node.child_by_field_name("arguments")) else {
        return;
    };
    let mut arguments = named_children(list);
    arguments.retain(|part| !part.kind().ends_with("comment"));
    if arguments.is_empty() || !has_slash(context, node) {
        return;
    }
    let Some((resolved, _)) = context.resolver.call_formals(node) else {
        return;
    };
    let names = &resolved.method.names;
    if names.is_empty() {
        return;
    }
    let comments = find_comments(context, node, &arguments, start);
    let mut fix = Fix::new();
    for (at, commented) in comments.iter().enumerate() {
        let Some(name) = names.get(at).or_else(|| names.last()) else {
            continue;
        };
        if let Some(comment) = misplaced(commented, name) {
            let end = comment.pos + comment.text.len();
            let named = format!("/* {name}= */ ");
            fix = fix.insert(arguments[at].start_byte(), named).and(comment.pos, end, "");
        }
    }
    if !fix.is_empty() {
        let position = if node.kind() == "object_creation_expression" {
            node.start_byte()
        } else {
            list.start_byte()
        };
        context.report_fixed("ParameterComment", node, position, MESSAGE, &[fix]);
    }
}

/// The comment that names the parameter in another form than `/* name= */` before the argument.
fn misplaced<'c>(commented: &'c Commented, name: &str) -> Option<&'c Comment> {
    let is_right = |comment: &Comment| text_of_comment(comment).replace(' ', "") == format!("{name}=");
    if commented.before.iter().any(is_right) {
        return None;
    }
    let mut chosen = if commented.after.is_empty() {
        commented.before.iter()
    } else {
        commented.after.iter()
    };
    chosen.find(|comment| TRAILING_EQUALS.replace(&text_of_comment(comment), "") == name)
}

fn has_slash(context: &Context, node: Node) -> bool {
    let text = &context.file.text;
    let end = text[node.end_byte()..]
        .find('\n')
        .map_or(text.len(), |at| node.end_byte() + at);
    text[node.start_byte()..end].contains('/')
}
