//! javac reads Unicode escapes before tokens, so a comment can open or close with an escaped `/` or `*`
//! (`/* note */`) and a bracket or separator in code can be an escape (`a[0]`). The grammar sees none of
//! that. In the masked text such a comment delimiter becomes the plain one, written at the edge of the delimiter
//! that keeps the comment's span (`/*` first, `*/` last, the rest spaces), and an escaped separator becomes the
//! character itself, where a node that starts at it starts (`(`, `[`, `{`, `,`) or ends at it ends (`)`, `]`,
//! `}`, `;`). Escapes of other tokens (quotes, operators, digits, keywords) are left, so the file stays broken.

struct Unit {
    value: u16,
    start: usize,
    end: usize,
    escaped: bool,
}

/// The file as javac reads it: one unit per character, a Unicode escape (after an even run of backslashes) as the
/// unit it stands for, with the byte span it is written in.
fn units(text: &str) -> Vec<Unit> {
    let raw = text.as_bytes();
    let mut out = Vec::new();
    let mut backslashes = 0usize;
    let mut at = 0;
    while at < raw.len() {
        if raw[at] == b'\\' && backslashes.is_multiple_of(2) && raw.get(at + 1) == Some(&b'u') {
            let mut digits = at + 1;
            while raw.get(digits) == Some(&b'u') {
                digits += 1;
            }
            let value = raw
                .get(digits..digits + 4)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u16::from_str_radix(hex, 16).ok());
            if let Some(value) = value.filter(|_| raw[digits..digits + 4].iter().all(u8::is_ascii_hexdigit)) {
                out.push(Unit {
                    value,
                    start: at,
                    end: digits + 4,
                    escaped: true,
                });
                backslashes = 0;
                at = digits + 4;
                continue;
            }
        }
        backslashes = if raw[at] == b'\\' { backslashes + 1 } else { 0 };
        let width = text[at..].chars().next().map_or(1, char::len_utf8);
        out.push(Unit {
            value: if width == 1 { u16::from(raw[at]) } else { 0xffff },
            start: at,
            end: at + width,
            escaped: false,
        });
        at += width;
    }
    out
}

fn is(unit: Option<&Unit>, ascii: u8) -> bool {
    unit.is_some_and(|unit| unit.value == u16::from(ascii))
}

#[derive(PartialEq)]
enum State {
    Code,
    Line,
    Block,
    Quoted(u8),
    TextBlock,
}

/// The rewrites: the byte span and what it becomes, as many bytes long; and whether an escaped line break ends a
/// `//` comment, which the grammar cannot see (the code after it reads as part of the comment).
fn rewrites(units: &[Unit]) -> (Vec<(usize, usize, Vec<u8>)>, bool) {
    let mut out = Vec::new();
    let mut cut = false;
    let mut state = State::Code;
    let mut at = 0;
    let pair = |first: &Unit, second: &Unit, plain: &[u8; 2], last: bool| {
        let length = second.end - first.start;
        let mut bytes = vec![b' '; length];
        let from = if last { length - 2 } else { 0 };
        bytes[from..from + 2].copy_from_slice(plain);
        (first.start, second.end, bytes)
    };
    while at < units.len() {
        let (here, next) = (&units[at], units.get(at + 1));
        let escaped_pair = here.escaped || next.is_some_and(|next| next.escaped);
        match state {
            State::Code if is(Some(here), b'/') && (is(next, b'*') || is(next, b'/')) => {
                let next = &units[at + 1];
                if escaped_pair {
                    out.push(pair(
                        here,
                        next,
                        if next.value == u16::from(b'*') { b"/*" } else { b"//" },
                        false,
                    ));
                }
                state = if next.value == u16::from(b'*') {
                    State::Block
                } else {
                    State::Line
                };
                at += 2;
                continue;
            }
            State::Code if is(Some(here), b'"') && is(next, b'"') && is(units.get(at + 2), b'"') => {
                state = State::TextBlock;
                at += 3;
                continue;
            }
            State::Code if is(Some(here), b'"') || is(Some(here), b'\'') => state = State::Quoted(here.value as u8),
            State::Code if here.escaped => {
                if let Some(character) = u8::try_from(here.value).ok().filter(|byte| b"([{,)]};".contains(byte)) {
                    let mut bytes = vec![b' '; here.end - here.start];
                    let place = if b"([{,".contains(&character) {
                        0
                    } else {
                        bytes.len() - 1
                    };
                    bytes[place] = character;
                    out.push((here.start, here.end, bytes));
                }
            }
            State::Line if is(Some(here), b'\n') || is(Some(here), b'\r') => {
                cut |= here.escaped;
                state = State::Code;
            }
            State::Block if is(Some(here), b'*') && is(next, b'/') => {
                if escaped_pair {
                    out.push(pair(here, &units[at + 1], b"*/", true));
                }
                state = State::Code;
                at += 2;
                continue;
            }
            State::Quoted(_) if is(Some(here), b'\\') => at += 1,
            State::Quoted(quote) if is(Some(here), quote) || is(Some(here), b'\n') || is(Some(here), b'\r') => {
                state = State::Code;
            }
            State::TextBlock if is(Some(here), b'\\') => at += 1,
            State::TextBlock if is(Some(here), b'"') && is(next, b'"') && is(units.get(at + 2), b'"') => {
                state = State::Code;
                at += 3;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    (out, cut)
}

/// Whether a `//` comment of the file ends at an escaped line break (`\u000a`, `\u000d`).
pub(crate) fn cut_line_comment(text: &str) -> bool {
    text.contains("\\u") && rewrites(&units(text)).1
}

pub(super) fn mask_escaped_delimiters(text: &str, bytes: &mut Option<Vec<u8>>) {
    for (start, end, replacement) in rewrites(&units(text)).0 {
        bytes.get_or_insert_with(|| text.as_bytes().to_vec())[start..end].copy_from_slice(&replacement);
    }
}
