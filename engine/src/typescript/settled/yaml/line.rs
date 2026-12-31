//! One content line of the block style: `key:`, `key: value`, `- value` or `- key: value`.
use regex::Regex;
use std::sync::LazyLock;

static KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[A-Za-z0-9_$./][A-Za-z0-9_$./()-]*(?: [A-Za-z0-9_$./()-]+)*):(?: |$)").expect("a pattern")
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
}

impl Line {
    pub fn is_item(self) -> bool {
        self.is_item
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

/// A quoted scalar in the quotes that Prettier gives it.
fn is_quoted(value: &str, single_quote: bool) -> bool {
    let quote = if single_quote { '\'' } else { '"' };
    value
        .strip_prefix(quote)
        .and_then(|rest| rest.strip_suffix(quote))
        .is_some_and(|inside| !inside.contains(['\'', '"', '\\']) && !inside.contains("  "))
}

fn is_value(value: &str, single_quote: bool) -> bool {
    matches!(value, "[]" | "{}") || is_plain(value) || is_quoted(value, single_quote)
}

/// The line without its indent; nothing when it is not one of the forms.
pub fn parsed(rest: &str, single_quote: bool) -> Option<Line> {
    let item = rest.strip_prefix("- ");
    let body = item.unwrap_or(rest);
    let key = KEY.find(body);
    let value = key.map_or(body, |key| &body[key.end()..]);
    let is_block = matches!(value, "|" | "|-");
    let fits = match key {
        Some(key) => key.as_str().ends_with(':') && value.is_empty() || is_block || is_value(value, single_quote),
        None => item.is_some() && (is_block || is_value(value, single_quote)),
    };
    fits.then_some(Line {
        is_item: item.is_some(),
        has_key: key.is_some(),
        has_value: !value.is_empty(),
        is_block,
    })
}
