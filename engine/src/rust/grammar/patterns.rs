//! Whether a `{..}` group holds the fields of a struct pattern, told from the tokens around it.
use super::lexer::Tokens;

/// Whether the group that `open` starts is a struct pattern: a path stands before it, and behind it, or behind the
/// patterns around it, comes what only follows a pattern.
pub fn is_struct_pattern(tokens: &Tokens, open: usize) -> bool {
    tokens.at(open) == "{" && ends_pattern(tokens, open)
}

fn is_named(tokens: &Tokens, open: usize) -> bool {
    open > 0 && (tokens.is_word(open - 1) || tokens.before(open, 1) == ">")
}

fn ends_pattern(tokens: &Tokens, open: usize) -> bool {
    let mut open = open;
    loop {
        if tokens.at(open) == "{" && !is_named(tokens, open) {
            return false;
        }
        let Some(close) = tokens.partner(open) else {
            return false;
        };
        match tokens.at(close + 1) {
            "=" | "=>" | "|" | ":" | "in" => return true,
            "if" => return is_guard(tokens, close + 1),
            "," | ")" | "]" | "}" => {}
            _ => return false,
        }
        match tokens.around(open) {
            Some(outer) => open = outer,
            None => return false,
        }
    }
}

/// Whether an `if` is the guard of a match arm and not a statement of its own.
fn is_guard(tokens: &Tokens, start: usize) -> bool {
    let mut at = start + 1;
    loop {
        match tokens.at(at) {
            "=>" => return true,
            "" | "}" | ")" | "]" | ";" => return false,
            "(" | "[" | "{" => match tokens.partner(at) {
                Some(close) => at = close,
                None => return false,
            },
            _ => {}
        }
        at += 1;
    }
}

/// The turbofish of the path in front of a struct pattern, from its `::` to its `>`.
pub fn turbofish(tokens: &Tokens, open: usize) -> Option<(usize, usize)> {
    let close = open.checked_sub(1).filter(|close| tokens.at(*close) == ">")?;
    let start = tokens.generics_start(close)?;
    (tokens.before(start, 1) == "::").then(|| (start - 1, close))
}
