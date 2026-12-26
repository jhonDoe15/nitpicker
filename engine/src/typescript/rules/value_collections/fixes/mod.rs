//! The fixes and suggestions of the value collection rules. A proof that asks the type checker answers no where no
//! types
//! are known, so the fixes that need one are offered only with them.
pub mod copies;
pub mod extreme;
pub mod maps;
pub mod promises;
pub mod sets;
pub mod steps;

use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::member_chain;
use crate::typescript::rules::support::fixes::edits::is_declared;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

fn is_plain_member(node: &Node) -> bool {
    !node.is("MemberExpression")
        || !(node.flag("optional")
            || (node.flag("computed") && !node.node("property").is_some_and(|property| property.is("Literal"))))
}

/// `isSimpleValue`: a name, `this` or a literal, perhaps under plain member reads.
pub fn is_simple_value(node: Node) -> bool {
    let chain = member_chain(node);
    let base = chain
        .last()
        .is_some_and(|base| base.is("Identifier") || base.is("ThisExpression") || base.is("Literal"));
    chain.iter().all(is_plain_member) && base
}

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
