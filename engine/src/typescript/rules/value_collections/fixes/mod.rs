//! The fixes and suggestions of the value collection rules as the plugin offers them without type information, the
//! way the lint replay runs the rules: every proof that asks the type checker answers no there, so the fixes that
//! need one (`find` to `some`, `map(...).flat()` to `flatMap`, the length check, the `Map` and `reduce`
//! suggestions) are never offered and are not ported.
pub mod copies;
pub mod promises;
pub mod sets;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::is_declared;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

/// `isGlobalName`: no declaration in scope at the node defines the name.
pub fn is_global_name(context: &Context, node: Node, name: &str) -> bool {
    let Some((_, scopes)) = context.estree else {
        return false;
    };
    !is_declared(scopes, node, name)
}

/// `fixable`: the report's fix, when there is one.
pub fn fixing(edits: Option<Vec<Edit>>) -> Fixes {
    Fixes::fix(edits.unwrap_or_default())
}

/// `suggestible`: one suggestion with no `data`, when there is one.
pub fn suggesting(message_id: &str, edits: Option<Vec<Edit>>) -> Fixes {
    let suggest = edits
        .map(|edits| {
            vec![Suggestion {
                message_id: message_id.to_string(),
                data: None,
                edits,
            }]
        })
        .unwrap_or_default();
    Fixes {
        fix: Vec::new(),
        suggest,
    }
}

/// Where the next token starts after `end`, skipping what the TypeScript scanner skips: white space, comments, and
/// the characters it drops as invalid that the parser still accepts (NEL, zero-width space).
fn is_skipped(character: char) -> bool {
    is_space(character) || matches!(character, '\u{85}' | '\u{200B}')
}

/// The last character of the token before `start`, skipping what `token_after` skips.
pub fn char_before(context: &Context, start: u32) -> Option<char> {
    let text = context.file.text;
    let mut at = start as usize;
    loop {
        at = text[..at].trim_end_matches(is_skipped).len();
        match context
            .file
            .program
            .comments
            .iter()
            .find(|comment| comment.span.end as usize == at)
        {
            Some(comment) => at = comment.span.start as usize,
            None => return text[..at].chars().next_back(),
        }
    }
}

pub fn token_after(context: &Context, end: u32) -> Option<u32> {
    let text = context.file.text;
    let comments = &context.file.program.comments;
    let mut at = end as usize;
    loop {
        at += text
            .get(at..)?
            .find(|character: char| !is_skipped(character))
            .unwrap_or(text.len() - at);
        match comments.iter().find(|comment| comment.span.start as usize == at) {
            Some(comment) => at = comment.span.end as usize,
            None => return (at < text.len()).then_some(at as u32),
        }
    }
}
