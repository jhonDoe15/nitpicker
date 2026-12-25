//! The `explicitBooleanReturnType` suggestion on a predicate without a return type: `: boolean` after its
//! parameter list, the lone parameter of an arrow put in parentheses first.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::wrapping::is_parenthesized;
use crate::typescript::rules::support::fixes::{Edit, Suggestion};
use crate::typescript::rules::support::view::Node;

const RETURN_TYPE: &str = ": boolean";

/// Where the first `)` token at or after `from` starts: comments and string literals are no tokens of it.
fn closing_parenthesis(context: &Context, from: u32) -> Option<u32> {
    let text = context.file.text;
    let comments = &context.file.program.comments;
    let mut at = from as usize;
    let mut quote: Option<char> = None;
    while let Some(character) = text[at..].chars().next() {
        if let Some(open) = quote {
            if character == '\\' {
                at += 1 + text[at + 1..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            if character == open {
                quote = None;
            }
        } else if let Some(comment) = comments.iter().find(|comment| comment.span.start as usize == at) {
            at = comment.span.end as usize;
            continue;
        } else if matches!(character, '\'' | '"' | '`') {
            quote = Some(character);
        } else if character == ')' {
            return Some(at as u32);
        }
        at += character.len_utf8();
    }
    None
}

fn edits(context: &Context, predicate: Node) -> Option<Vec<Edit>> {
    let parameters = predicate.nodes("params");
    if let [only] = parameters.as_slice()
        && predicate.is("ArrowFunctionExpression")
        && !is_parenthesized(context, *only)
    {
        return Some(vec![
            Edit::insert(only.start(), "("),
            Edit::insert(only.end(), format!("){RETURN_TYPE}")),
        ]);
    }
    let from = parameters.last().map_or(predicate.start(), Node::end);
    let closing = closing_parenthesis(context, from)?;
    Some(vec![Edit::insert(closing + 1, RETURN_TYPE)])
}

/// The suggestion, for a function expression that names no return type.
pub fn explicit_return_type(context: &Context, predicate: Node) -> Option<Suggestion> {
    if predicate.node("returnType").is_some() {
        return None;
    }
    let edits = edits(context, predicate)?;
    Some(Suggestion {
        message_id: "explicitBooleanReturnType".to_string(),
        data: None,
        edits,
    })
}
