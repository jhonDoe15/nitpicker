//! The `useNullishCoalescing` suggestion of `no-falsy-default` (`nullishDefaultFix`): `||` becomes `??` in a
//! two-operand default, and `value ? value : fallback` becomes `value ?? fallback` for a plain fallback.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::token_after;

const SIMPLE_FALLBACKS: &[&str] = &[
    "Literal",
    "Identifier",
    "MemberExpression",
    "CallExpression",
    "NewExpression",
    "TemplateLiteral",
    "ArrayExpression",
    "ObjectExpression",
];

/// The first `||` token after the left operand, past the `)` that close it.
fn or_operator(context: &Context, left: Node) -> Option<u32> {
    let mut at = left.end();
    loop {
        let start = token_after(context, at)?;
        match context.file.text[start as usize..].chars().next()? {
            ')' => at = start + 1,
            '|' if context.file.text[start as usize..].starts_with("||") => return Some(start),
            _ => return None,
        }
    }
}

/// `orDefault`.
fn or_default(context: &Context, expression: Node) -> Option<Edit> {
    let mixes = expression
        .node("right")
        .is_some_and(|right| right.is("LogicalExpression"))
        || expression.parent().is_some_and(|parent| parent.is("LogicalExpression"));
    if mixes {
        return None;
    }
    let left = expression.node("left")?;
    let operator = or_operator(context, left)?;
    Some(Edit::replace(operator, operator + 2, "??"))
}

/// `ternaryDefault`.
fn ternary_default(context: &Context, identifier: Node, expression: Node) -> Option<Edit> {
    let alternate = expression.node("alternate")?;
    if !SIMPLE_FALLBACKS.contains(&alternate.kind()) || has_comment_in(context, expression.start(), expression.end()) {
        return None;
    }
    let text = format!("{} ?? {}", text_of(context, identifier), text_of(context, alternate));
    Some(Edit::replace(expression.start(), expression.end(), text))
}

/// `nullishDefaultFix(sourceCode, identifier)`.
pub fn nullish_default(context: &Context, identifier: Node) -> Option<Edit> {
    let expression = identifier.parent()?;
    if expression.is("LogicalExpression") {
        return (expression.node("left") == Some(identifier))
            .then(|| or_default(context, expression))
            .flatten();
    }
    let ternary = expression.is("ConditionalExpression") && expression.node("test") == Some(identifier);
    ternary
        .then(|| ternary_default(context, identifier, expression))
        .flatten()
}
