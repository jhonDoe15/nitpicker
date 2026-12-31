pub fn is_newline(text: &str) -> bool {
    matches!(text, "\n" | "\r\n" | "\r")
}

/// Where each line starts, `0` included; a text that ends with a line break has a last, empty line.
pub fn line_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut offsets = vec![0];
    let mut at = 0;
    while at < bytes.len() {
        let pair = bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n');
        let broken = matches!(bytes[at], b'\r' | b'\n');
        at += if pair { 2 } else { 1 };
        if broken {
            offsets.push(at);
        }
    }
    offsets
}

pub fn count(text: &str) -> usize {
    line_offsets(text).len() - 1
}

/// The offset behind the first line break.
pub fn first_break(text: &str) -> Option<usize> {
    line_offsets(text).get(1).copied()
}

/// The lines with their line breaks; no empty line after a last line break.
pub fn lines(text: &str) -> Vec<&str> {
    let mut offsets = line_offsets(text);
    offsets.push(text.len());
    let pairs = offsets.windows(2);
    pairs
        .filter(|pair| pair[0] < pair[1])
        .map(|pair| &text[pair[0]..pair[1]])
        .collect()
}

pub fn line_ending(line: &str) -> &'static str {
    match () {
        () if line.ends_with("\r\n") => "\r\n",
        () if line.ends_with('\n') => "\n",
        () if line.ends_with('\r') => "\r",
        () => "",
    }
}

pub fn guess_separator(text: &str) -> &'static str {
    match text.find(['\r', '\n']) {
        Some(at) if text[at..].starts_with("\r\n") => "\r\n",
        Some(at) if text[at..].starts_with('\r') => "\r",
        _ => "\n",
    }
}

/// The length as Java counts it, in UTF-16 units.
pub fn width(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    }
}

/// White space as `CharMatcher.whitespace()` has it.
pub fn is_space(character: char) -> bool {
    matches!(character, '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
        | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// White space as `Character.isWhitespace` and `String.strip` have it.
pub fn is_strippable(sign: char) -> bool {
    let is_kept = matches!(sign, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}');
    matches!(sign, '\u{1c}'..='\u{1f}') || !is_kept && is_space(sign)
}

/// `String.trim()`: every character up to the space goes.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|character| character <= ' ')
}
