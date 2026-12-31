//! One content line of the block style: `key:`, `key: value`, `- value` or `- key: value`.
use regex::Regex;
use std::sync::LazyLock;

static KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_$./][^\s\p{Cc}:#]*(?: [^\s\p{Cc}:#]+)*:(?: |$)").expect("a pattern")
});

/// What a line allows on the line below it, besides a return to an open level.
#[derive(Default, Clone, Copy)]
pub enum Opens {
    #[default]
    Nothing,
    /// A value of its own, one level further in.
    Child(usize),
    /// The other keys of the mapping that a sequence item starts.
    Sibling(usize),
}

#[derive(Clone, Copy)]
pub struct Line {
    is_item: bool,
    has_key: bool,
    has_value: bool,
    is_block: bool,
    breaks_when_long: bool,
}

impl Line {
    pub fn is_item(self) -> bool {
        self.is_item
    }

    /// Whether Prettier breaks the line when it is too long: it moves the value down or opens `[]` and `{}`. A scalar stays where it is,
    /// as its text is never folded without `proseWrap`, which this check does not take.
    pub fn breaks_when_long(self) -> bool {
        self.breaks_when_long
    }

    pub fn opens(self, indent: usize) -> Opens {
        let key_at = if self.is_item { indent + 2 } else { indent };
        match (self.has_key, self.has_value) {
            (true, false) => Opens::Child(key_at + 2),
            (true, true) if self.is_item => Opens::Sibling(key_at),
            _ => Opens::Nothing,
        }
    }

    /// The indent that the lines of a block scalar started here have to be deeper than.
    pub fn block_header(self, indent: usize) -> Option<usize> {
        let at = if self.is_item && self.has_key {
            indent + 2
        } else {
            indent
        };
        self.is_block.then_some(at)
    }
}

fn is_plain(value: &str) -> bool {
    let starts = value
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric() || "_$./(^~+=<".contains(first))
        || value.starts_with('-') && !value.starts_with("- ") && value.len() > 1;
    starts
        && !value.contains(": ")
        && !value.contains(" #")
        && !value.contains("  ")
        && !value.ends_with(':')
        && value.chars().all(|each| !each.is_control())
}

/// The text of a quoted scalar without its quotes; nothing when the value is not one whole such scalar.
fn inside(value: &str, quote: char) -> Option<&str> {
    let inside = value.strip_prefix(quote)?.strip_suffix(quote)?;
    let mut rest = inside.chars();
    while let Some(each) = rest.next() {
        let escapes = if quote == '"' { '\\' } else { '\'' };
        if each == escapes {
            let next = rest.next()?;
            if quote == '\'' && next != '\'' {
                return None;
            }
        } else if each == quote {
            return None;
        }
    }
    Some(inside)
}

/// A quoted scalar in the quotes that Prettier gives it: it keeps the ones of a text with an escape or with the other
/// quote, and gives the preferred ones to any other.
fn is_quoted(value: &str, single_quote: bool) -> bool {
    let is_kept = if let Some(text) = inside(value, '\'') {
        text.contains(['\\', '"']) || single_quote && !text.contains('\'')
    } else if let Some(text) = inside(value, '"') {
        let has_other_escape = text.replace("\\\"", "").contains('\\');
        has_other_escape || !text.contains('"') && (text.contains('\'') || !single_quote)
    } else {
        false
    };
    is_kept && !value.contains("  ")
}

fn is_value(value: &str, single_quote: bool) -> bool {
    matches!(value, "[]" | "{}") || is_plain(value) || is_quoted(value, single_quote)
}

/// The key of a line, with its `:` and the space after it.
fn key_length(body: &str, single_quote: bool) -> Option<usize> {
    let Some(quote @ ('\'' | '"')) = body.chars().next() else {
        return KEY.find(body).map(|key| key.end());
    };
    let end = body[1..].find(quote)? + 2;
    let after = body[end..].strip_prefix(':')?;
    let space = usize::from(after.starts_with(' '));
    (is_quoted(&body[..end], single_quote) && (after.is_empty() || space == 1)).then_some(end + 1 + space)
}

/// The line without its indent; nothing when it is not one of the forms.
pub fn parsed(rest: &str, single_quote: bool) -> Option<Line> {
    let item = rest.strip_prefix("- ");
    let body = item.unwrap_or(rest);
    let key = key_length(body, single_quote);
    let value = &body[key.unwrap_or(0)..];
    let is_block = matches!(value, "|" | "|-" | ">" | ">-");
    let fits = match key {
        Some(length) => {
            body[..length].ends_with(':') && value.is_empty() || is_block || is_value(value, single_quote)
        }
        None => item.is_some() && (is_block || is_value(value, single_quote)),
    };
    fits.then_some(Line {
        is_item: item.is_some(),
        has_key: key.is_some(),
        has_value: !value.is_empty(),
        is_block,
        breaks_when_long: key.is_some() && is_block || matches!(value, "[]" | "{}"),
    })
}
