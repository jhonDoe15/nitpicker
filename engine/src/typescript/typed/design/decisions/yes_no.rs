//! Whether a `switch` picks among its cases or only asks a yes or no question about the value.
use super::super::syntax::{T, expression, own_text, unwrap};
use crate::typescript::types::tables::kind as K;

const NEVER_HERE: [&str; 3] = ["never", "unreachable", "exhaustive"];

/// Whether a clause does more than answer `true` or `false`. One that does nothing, throws or calls a function that
/// marks the case as impossible (`assertNever`) says nothing about it.
pub fn selects(t: T, clause: u32) -> bool {
    let mut statements = t.listed(clause, "statements");
    if let [block] = statements[..]
        && t.kind(block) == K::BLOCK
    {
        statements = t.listed(block, "statements");
    }
    let [only] = statements[..] else {
        return !statements.is_empty();
    };
    let kind = t.kind(only);
    if !matches!(kind, K::RETURN_STATEMENT | K::EXPRESSION_STATEMENT) {
        return !matches!(kind, K::THROW_STATEMENT | K::BREAK_STATEMENT);
    }
    let Some(answer) = expression(t, only).map(|answer| unwrap(t, answer)) else {
        return true;
    };
    let asks = kind == K::RETURN_STATEMENT && matches!(t.kind(answer), K::TRUE_KEYWORD | K::FALSE_KEYWORD);
    !asks && !never_comes_here(t, answer)
}

fn never_comes_here(t: T, answer: u32) -> bool {
    t.kind(answer) == K::CALL_EXPRESSION
        && expression(t, answer)
            .filter(|callee| t.kind(*callee) == K::IDENTIFIER)
            .is_some_and(|callee| {
                let name = own_text(t, callee).to_lowercase();
                NEVER_HERE.iter().any(|part| name.contains(part))
            })
}
