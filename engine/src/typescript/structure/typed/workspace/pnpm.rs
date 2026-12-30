//! The `packages` of a `pnpm-workspace.yaml`, written as a block or in brackets.
use crate::project::js_trim;
use crate::project::patterns::js_regex;
use regex::Regex;
use std::sync::LazyLock;

static KEY: LazyLock<Regex> = LazyLock::new(|| js_regex(r"^packages\s*:(.*)$", false));
static NEXT_KEY: LazyLock<Regex> = LazyLock::new(|| js_regex(r"^[^\s#-]", false));
static ITEM: LazyLock<Regex> = LazyLock::new(|| js_regex(r"^\s*-(.*)$", false));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| js_regex(r"(?:^|\s)#.*$", false));

fn unquoted(text: &str) -> String {
    let text = js_trim(text);
    let inner = |quote: char| text.strip_prefix(quote)?.strip_suffix(quote);
    inner('\'').or_else(|| inner('"')).unwrap_or(text).to_string()
}

fn in_brackets(first: &str, rest: &[String]) -> Vec<String> {
    let mut text = first.to_string();
    if !first.contains(']') {
        let closing = rest.iter().position(|line| line.contains(']')).map_or(0, |at| at + 1);
        for line in &rest[..closing] {
            text = format!("{text} {line}");
        }
    }
    let start = text.find('[').map_or(0, |at| at + 1);
    let end = text.rfind(']').unwrap_or(text.len().saturating_sub(1)).max(start);
    (text[start..end].split(',').map(unquoted))
        .filter(|item| !item.is_empty())
        .collect()
}

fn in_block(rest: &[String]) -> Vec<String> {
    (rest.iter())
        .take_while(|line| !NEXT_KEY.is_match(line))
        .filter_map(|line| ITEM.captures(line))
        .map(|item| unquoted(&item[1]))
        .collect()
}

pub fn packages(text: &str) -> Vec<String> {
    let clean = |line: &str| {
        COMMENT
            .replace(line, "")
            .trim_end_matches(crate::project::is_js_space)
            .to_string()
    };
    let lines: Vec<String> = (text.split('\n'))
        .map(|line| clean(line.strip_suffix('\r').unwrap_or(line)))
        .collect();
    let found = (lines.iter().enumerate()).find_map(|(at, line)| Some((at, KEY.captures(line)?)));
    let Some((at, key)) = found else { return Vec::new() };
    let inline = js_trim(&key[1]);
    if inline.starts_with('[') {
        in_brackets(inline, &lines[at + 1..])
    } else {
        in_block(&lines[at + 1..])
    }
}
