use std::sync::LazyLock;

use regex::Regex;

static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#""""(?:[^\\]|\\(?s:.))*?""""#,
        r#"|"(?:[^"\\\n]|\\[^\n\r\x{2028}\x{2029}])*""#,
        r"|'(?:[^'\\\n]|\\[^\n\r\x{2028}\x{2029}])*'",
        r"|//[^\n]*",
        r"|/\*(?s:.)*?\*/",
    ))
    .expect("a valid pattern")
});
static GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*\n[ \t]*$").expect("a valid pattern"));

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Markdown,
    Javadoc,
}

pub struct Doc {
    pub kind: Kind,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// JavaScript counts U+FEFF as white space and U+0085 not, the other way round from Rust. Each is replaced by a
/// character of the same length that Rust classes the right way.
pub fn spaced_as_javascript(text: &str) -> String {
    text.replace('\u{feff}', "\u{3000}").replace('\u{85}', "\u{a4}")
}

fn words_of(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn is_short_title(text: &str) -> bool {
    let words = words_of(text).len();
    (1..=5).contains(&words) && !text.contains('@') && !text.contains('.')
}

fn only_asterisks(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte == b'*')
}

fn is_single_line_banner(trimmed: &str) -> bool {
    if only_asterisks(trimmed) {
        return true;
    }
    let start = trimmed.len() - trimmed.trim_start_matches('*').len();
    let end = trimmed.trim_end_matches('*').len().max(start);
    let middle = &trimmed[start..end];
    if start < 2 || trimmed.len() - end < 2 || middle.contains('*') || middle.contains('\n') {
        return false;
    }
    let spaced = middle.starts_with(char::is_whitespace) && middle.ends_with(char::is_whitespace);
    let thick = trimmed.starts_with("***") && trimmed.ends_with("***");
    (spaced || thick) && is_short_title(middle)
}

fn is_asterisk_banner(body: &str) -> bool {
    if !body.contains('\n') {
        return is_single_line_banner(body.trim());
    }
    let lines: Vec<&str> = body
        .split('\n')
        .map(|line| {
            let line = line.trim();
            let bare = line.strip_prefix('*').filter(|rest| !rest.starts_with('*'));
            bare.map_or(line, str::trim)
        })
        .filter(|line| !line.is_empty())
        .collect();
    match lines[..] {
        [only] => is_single_line_banner(only),
        _ if lines.len() > 1 && lines.iter().all(|line| only_asterisks(line)) => true,
        [top, title, bottom] => only_asterisks(top) && only_asterisks(bottom) && is_short_title(title),
        _ => false,
    }
}

fn doc_of(token: &str) -> Option<(Kind, &str)> {
    if token.starts_with("///") && !token.starts_with("////") {
        return Some((Kind::Markdown, &token[3..]));
    }
    if !token.starts_with("/**") || token.starts_with("/**/") || token.starts_with("/***") {
        return None;
    }
    let banner = token.get(3..token.len() - 2).unwrap_or_default();
    (!is_asterisk_banner(banner)).then(|| (Kind::Javadoc, &token[2..token.len() - 2]))
}

fn blank(code: &mut [u8]) {
    for byte in code {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

/// The source with comments blanked and literals emptied, byte for byte, and its documentation comments.
pub fn read(source: &str) -> (String, Vec<Doc>) {
    let mut code = source.as_bytes().to_vec();
    let mut docs: Vec<Doc> = Vec::new();
    for found in TOKENS.find_iter(source) {
        let token = found.as_str();
        if let Some((kind, text)) = doc_of(token) {
            match docs.last_mut() {
                Some(last)
                    if kind == Kind::Markdown
                        && last.kind == Kind::Markdown
                        && GAP.is_match(&source[last.end..found.start()]) =>
                {
                    last.text = format!("{}\n{text}", last.text);
                    last.end = found.end();
                }
                _ => docs.push(Doc {
                    kind,
                    text: text.to_owned(),
                    start: found.start(),
                    end: found.end(),
                }),
            }
        }
        if token.starts_with('/') {
            blank(&mut code[found.range()]);
        } else {
            let quote = if token.starts_with(r#"""""#) { 3 } else { 1 };
            blank(&mut code[found.start() + quote..found.end() - quote]);
        }
    }
    (String::from_utf8(code).expect("whole characters are blanked"), docs)
}
