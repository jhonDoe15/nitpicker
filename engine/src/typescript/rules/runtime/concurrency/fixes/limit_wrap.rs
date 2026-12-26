//! `limitWrapFix` (`limit-wrap-fix.mts`): a limiter is made before the statement, and each call runs through it.
use super::FAN_OUT_LIMIT;
use super::deadline::is_under_deadline;
use super::packages::{Dependency, importing_dependency};
use super::shape::map_shape;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, token_char_after, token_char_before};
use crate::typescript::rules::support::fixes::names::free_name;
use crate::typescript::rules::support::nodes::{enclosing_function, is_function};
use crate::typescript::rules::support::view::Node;

const P_LIMIT: Dependency = Dependency {
    module: "p-limit",
    local: "pLimit",
    esm_only_from: 4,
};

/// The statement of a block, in a function, that the limiter can be made before.
fn statement_of(call: Node) -> Option<Node> {
    let statement = call
        .ancestors()
        .take_while(|ancestor| !is_function(*ancestor))
        .find(|ancestor| ancestor.parent().is_some_and(|holder| holder.is("BlockStatement")))?;
    enclosing_function(statement).map(|_| statement)
}

fn declaring(text: &str, statement: Node, declaration: &str) -> Edit {
    let start = statement.start() as usize;
    let line = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let indent = &text[line..start];
    let separator = if indent.trim_matches([' ', '\t']).is_empty() {
        format!("\n{indent}")
    } else {
        " ".to_string()
    };
    Edit::insert(statement.start(), format!("{declaration}{separator}"))
}

/// Where the arrow of the callback ends: before its body and the parentheses around that.
fn arrow_end(context: &Context, body: Node) -> Option<u32> {
    let mut at = body.start();
    loop {
        match token_char_before(context, at)? {
            (start, '(') => at = start,
            (start, '>') => return Some(start + 1),
            _ => return None,
        }
    }
}

fn wrapping_body(context: &Context, callback: Node, limiter: &str) -> Option<Edit> {
    let arrow_end = arrow_end(context, callback.node("body")?)?;
    let (start, _) = token_char_after(context, arrow_end)?;
    if has_comment_in(context, arrow_end - 2, start) {
        return None;
    }
    let body = &context.file.text[start as usize..callback.end() as usize];
    let inner = if callback.flag("async") { "async " } else { "" };
    let text = format!(" {limiter}({inner}() => {body})");
    Some(Edit::replace(arrow_end, callback.end(), text))
}

pub fn limit_wrap_fix(context: &Context, call: Node) -> Option<Vec<Edit>> {
    let (_, scopes) = context.estree?;
    let callback = map_shape(call)?.callback;
    let statement = statement_of(call)?;
    if !callback.is("ArrowFunctionExpression") || is_under_deadline(context, call) {
        return None;
    }
    let (local, mut edits) = importing_dependency(context, call, &P_LIMIT)?;
    let limiter = free_name(scopes, &[call], call, "limit")?;
    let declaration = format!("const {limiter} = {local}({FAN_OUT_LIMIT});");
    edits.push(declaring(context.file.text, statement, &declaration));
    edits.push(wrapping_body(context, callback, &limiter)?);
    Some(edits)
}
