//! `shared/rules/query-text/query-text.mts`: what makes query text malformed. Offsets and slices count UTF-16 code
//! units, as the JavaScript original does, and `\b` is the ASCII word boundary of its `/iu` patterns.
use fancy_regex::Regex as Backtracking;
use regex::Regex;
use std::sync::LazyLock;

pub const OPAQUE: &str = "\u{1}";
const SNIPPET: usize = 40;
const PROSE_WORDS: usize = 2;
const SCRIPT_CALL: &str = "redis.call(";
const KEYWORDS: [&str; 20] = [
    "select", "from", "where", "and", "or", "on", "set", "values", "join", "group", "order", "by", "having", "limit",
    "offset", "union", "then", "else", "end", "local",
];

static FULL_QUERY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^\s*(?:select|insert\s+into|update\s+\S+\s+set|delete\s+from|merge\s+into|with\s+\S+\s+as)(?-u:\b)",
    )
    .expect("pattern")
});
static FRAGMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:and|or|where|order\s+by|group\s+by|having|limit|set|on|(?:left\s+|inner\s+|right\s+)?join)(?-u:\b)").expect("pattern")
});
// The fancy-regex patterns spell the ASCII `\b` of the original as a lookaround, as they take no `(?-u:)` group.
static END_OPERATOR: LazyLock<Backtracking> = LazyLock::new(|| {
    Backtracking::new(r"(?i)(?:<>|!=|<=|>=|(?<![-=<>!])[=<>]|(?<![A-Za-z0-9_])(?:not\s+)?(?:i?like|in|between))\s*$")
        .expect("pattern")
});
static MID_OPERATOR: LazyLock<Backtracking> = LazyLock::new(|| {
    Backtracking::new(r"(?i)(?:<>|!=|<=|>=|(?<![-=<>!])=|(?<![A-Za-z0-9_])(?:i?like|in))\s+(?:and|or|order|group|limit|having|union)(?![A-Za-z0-9_])").expect("pattern")
});
static STRUCTURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:from|where|set|values|join|and|or|on|having)(?-u:\b)").expect("pattern")
});
static INSERT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)insert\s+into\s+[^\s(]+\s*\(([^)]*)\)\s*values\s*\(").expect("pattern"));
static PROSE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(?:the|this|that|these|those|are|was|were|been|of|to|which|because|should|would|could)(?-u:\b)",
    )
    .expect("pattern")
});
static WORD_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_]$").expect("pattern"));
static WORD_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_]").expect("pattern"));
static FIRST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Za-z]+)").expect("pattern"));
static LAST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([A-Za-z]+)$").expect("pattern"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("pattern"));

pub enum Problem {
    Operand { snippet: String },
    Count { columns: usize, values: usize },
    Joined { snippet: String },
}

pub fn is_full_query(text: &str) -> bool {
    FULL_QUERY.is_match(text)
}

fn is_query_text(text: &str) -> bool {
    FULL_QUERY.is_match(text) || FRAGMENT.is_match(text)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn string_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// The code units outside quotes, from `from`, with their indexes.
fn code_characters(text: &[u16], from: usize) -> Vec<(usize, u16)> {
    let mut quote = 0u16;
    let mut found = Vec::new();
    for (offset, &character) in text.iter().enumerate().skip(from) {
        if quote != 0 {
            quote = if character == quote { 0 } else { quote };
        } else if character == u16::from(b'\'') || character == u16::from(b'"') {
            quote = character;
        } else {
            found.push((offset, character));
        }
    }
    found
}

fn step(character: u16, brackets: bool) -> i32 {
    match u8::try_from(character).ok() {
        Some(b'(') => 1,
        Some(b'[' | b'{') if brackets => 1,
        Some(b')') => -1,
        Some(b']' | b'}') if brackets => -1,
        _ => 0,
    }
}

fn top_level_count(text: &[u16]) -> usize {
    let mut depth = 0;
    let mut count = usize::from(!string_of(text).trim().is_empty());
    for (_, character) in code_characters(text, 0) {
        depth += step(character, true);
        count += usize::from(character == u16::from(b',') && depth == 0);
    }
    count
}

fn values_list(text: &[u16], from: usize) -> Option<Vec<u16>> {
    let mut depth = 1;
    for (index, character) in code_characters(text, from) {
        depth += step(character, false);
        if depth == 0 {
            return Some(text[from..index].to_vec());
        }
    }
    None
}

fn column_count_problem(text: &str) -> Option<Problem> {
    let found = INSERT.captures(text)?;
    let whole = found.get(0)?;
    let all = units(text);
    let values = values_list(&all, utf16_len(&text[..whole.end()]))?;
    let column_list = found.get(1).map_or("", |list| list.as_str());
    if string_of(&values).contains(OPAQUE) || column_list.contains(OPAQUE) {
        return None;
    }
    let columns = top_level_count(&units(column_list));
    let given = top_level_count(&values);
    (columns != given).then_some(Problem::Count { columns, values: given })
}

fn around(text: &str, index: usize) -> String {
    let all = units(text);
    let start = index.saturating_sub(SNIPPET);
    let end = (index + SNIPPET).min(all.len());
    let slice = string_of(&all[start.min(end)..end]).replace(OPAQUE, "?");
    SPACES.replace_all(&slice, " ").trim().to_string()
}

fn operand_problem(text: &str, complete: bool) -> Option<Problem> {
    if !STRUCTURE.is_match(text) {
        return None;
    }
    let middle = MID_OPERATOR.find(text).ok().flatten();
    let found = middle.or_else(|| {
        if complete {
            END_OPERATOR.find(text).ok().flatten()
        } else {
            None
        }
    })?;
    Some(Problem::Operand {
        snippet: around(text, utf16_len(&text[..found.start()])),
    })
}

pub fn query_text_problem(text: &str, complete: bool) -> Option<Problem> {
    if !is_query_text(text) || PROSE_WORD.find_iter(text).count() >= PROSE_WORDS {
        return None;
    }
    operand_problem(text, complete).or_else(|| column_count_problem(text))
}

fn joined_snippet(left: &str, right: &str) -> String {
    let (left, right) = (units(left), units(right));
    let half = SNIPPET / 2;
    let joined = format!(
        "{}{}",
        string_of(&left[left.len().saturating_sub(half)..]),
        string_of(&right[..half.min(right.len())])
    );
    SPACES.replace_all(&joined, " ").into_owned()
}

pub fn run_together(left: &str, right: &str) -> Option<Problem> {
    let last = LAST_WORD.captures(left).map(|found| found[1].to_lowercase());
    let first = FIRST_WORD.captures(right).map(|found| found[1].to_lowercase());
    let together = WORD_END.is_match(left) && WORD_START.is_match(right);
    let keyword = last.is_some_and(|word| KEYWORDS.contains(&word.as_str()))
        || first.is_some_and(|word| KEYWORDS.contains(&word.as_str()));
    let query = is_query_text(left) || is_query_text(right) || format!("{left}{right}").contains(SCRIPT_CALL);
    (together && keyword && query).then(|| Problem::Joined {
        snippet: joined_snippet(left, right),
    })
}

pub fn message(problem: &Problem) -> String {
    match problem {
        Problem::Operand { snippet } => format!(
            "The query text `...{snippet}...` has a comparison operator with no operand after it, so the statement fails on the path that uses this fragment. Add a bind placeholder or the value."
        ),
        Problem::Count { columns, values } => {
            format!(
                "The INSERT lists {columns} columns but {values} values. Give each column one value or bind placeholder."
            )
        }
        Problem::Joined { snippet } => format!(
            "The query parts join into `...{snippet}...`, which runs two words together. Start each appended fragment with a space."
        ),
    }
}
