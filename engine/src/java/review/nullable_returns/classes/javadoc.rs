//! The methods whose documentation says that they may return `null`.
use crate::java::tokens::is_space;
use regex::Regex;
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

/// The `@return` text of a method by its name and the line of that name.
pub type Documented<'a> = FxHashMap<(&'a str, u32), String>;

const OPEN: &str = "/**";
const CLOSE: &str = "*/";

struct Patterns {
    annotations: Regex,
    head: Regex,
    margin: Regex,
    spaces: Regex,
    negated: Regex,
    null_in_null_out: Regex,
    may_be_null: Regex,
}

/// Writes `\b` and `\w` as the ASCII classes that they are in JavaScript.
fn ascii(pattern: &str) -> Regex {
    let pattern = pattern.replace(r"\b", r"(?-u:\b)").replace(r"\w", "0-9A-Za-z_");
    Regex::new(&pattern).expect("pattern")
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| Patterns {
        annotations: ascii(r"^\s*(?:@[\w]+(?:\([^)]*\))?\s*)*"),
        head: ascii(r"^[\w.<>\[\],?\s]*\("),
        margin: ascii(r"\n\s*\*"),
        spaces: ascii(r"\s+"),
        negated: ascii(concat!(
            r"(?i)\b(?:never|always|not|non|neither|nor|no|without|instead of|rather than|cannot|can't",
            r"|default implementation)\b[^.;]{1,24}\bnull",
        )),
        null_in_null_out: ascii(concat!(
            r"(?i)\bnull\s+(?:if|when|for)\s+(?:the\s+)?[\w\s]{0,24}?\b(?:is|are|was)\s+",
            r"(?:\{@code\s+|<code>)?null\b",
        )),
        may_be_null: ascii(concat!(
            r"(?i)\bnull\s+(?:if|when|otherwise|unless|in case|on|for|where|as)\b",
            r"|\bor\s+(?:\{@code\s+|<code>)?null\b",
            r"|\b(?:may|can|might|will|could)\s+(?:also\s+)?(?:be|return)\s+(?:\{@code\s+|<code>)?null\b",
            r"|^\s*(?:\{@code\s+|<code>)?null\b",
            r"|\bnull\s+(?:is returned|means)\b",
        )),
    })
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The name of the method declared after a comment that ends at `start`, and where it stands.
fn declared_name(text: &str, start: usize) -> Option<(&str, usize)> {
    let Patterns { annotations, head, .. } = patterns();
    let from = start + annotations.find(&text[start..]).map_or(0, |found| found.end());
    let found = head.find(&text[from..])?.as_str();
    let declaration = found[..found.len() - 1].trim_end_matches(is_space);
    let name = declaration.rsplit(is_space).next()?;
    let typed = declaration[..declaration.len() - name.len()].contains(|letter| !is_space(letter));
    (typed && name.bytes().all(is_word)).then(|| (name, from + declaration.len() - name.len()))
}

fn starts_tag(rest: &str) -> bool {
    let line = rest.trim_start_matches(is_space);
    let line = line.strip_prefix('*').unwrap_or(line).trim_start_matches(is_space);
    line.strip_prefix('@')
        .and_then(|tag| tag.bytes().next())
        .is_some_and(is_word)
}

/// The text of the first `@return` of a comment, up to the next tag.
fn return_tag(comment: &str) -> &str {
    const TAG: &str = "@return";
    let after = comment
        .match_indices(TAG)
        .map(|(at, _)| &comment[at + TAG.len()..])
        .find(|rest| !rest.bytes().next().is_some_and(is_word));
    let Some(rest) = after else { return "" };
    let end = rest
        .match_indices('\n')
        .map(|(at, _)| at)
        .find(|at| starts_tag(&rest[at + 1..]));
    &rest[..end.unwrap_or(rest.len())]
}

fn says_nullable(tag: &str) -> bool {
    let patterns = patterns();
    tag.contains(['n', 'N'])
        && patterns.may_be_null.is_match(tag)
        && !patterns.negated.is_match(tag)
        && !patterns.null_in_null_out.is_match(tag)
}

pub fn documented_nullable(text: &str) -> Documented<'_> {
    let mut found = Documented::default();
    if !text.contains("@return") {
        return found;
    }
    let (mut line, mut offset) = (1, 0);
    for (open, _) in text.match_indices(OPEN) {
        let start = open + OPEN.len();
        let Some(close) = text[start..].find(CLOSE).map(|at| start + at) else {
            continue;
        };
        let Some((name, at)) = declared_name(text, close + CLOSE.len()).filter(|_| open >= offset) else {
            continue;
        };
        line += u32::try_from(text[offset..at].matches('\n').count()).expect("a line count");
        offset = at;
        let comment = &text[start..close];
        if !comment.contains("@return") {
            continue;
        }
        let comment = patterns().margin.replace_all(comment, "\n");
        let tag = patterns().spaces.replace_all(return_tag(&comment), " ");
        if says_nullable(&tag) {
            found.insert((name, line), tag.into_owned());
        }
    }
    found
}
