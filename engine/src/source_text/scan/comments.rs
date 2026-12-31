use crate::source_text::{is_space, trimmed};

pub fn block_end(rest: &str, nested: bool) -> usize {
    let bytes = rest.as_bytes();
    let mut at = 2;
    let mut depth = 1;
    while at + 1 < bytes.len() {
        match (bytes[at], bytes[at + 1]) {
            (b'/', b'*') => {
                depth += i32::from(nested);
                at += 2;
            }
            (b'*', b'/') => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return at;
                }
            }
            _ => at += 1,
        }
    }
    rest.len()
}

pub fn words(line: &str, continued: bool) -> Vec<String> {
    let line = trimmed(line);
    let marker = comment_marker(line);
    let mut words: Vec<&str> = line[marker..].split(is_space).filter(|word| !word.is_empty()).collect();
    if continued
        && let Some(first) = words.first_mut()
        && first.starts_with('*')
        && *first != "*/"
    {
        *first = &first[1..];
    }
    let all = std::iter::once(&line[..marker]).chain(words);
    all.filter(|word| !word.is_empty())
        .map(|word| format!("\u{1}{word}"))
        .collect()
}

fn comment_marker(line: &str) -> usize {
    if line.starts_with("/**") {
        return 3;
    }
    if line.starts_with("/*") {
        return 2;
    }
    let slashes = line.len() - line.trim_start_matches('/').len();
    if slashes >= 2 {
        return slashes;
    }
    line.len() - line.trim_start_matches('#').len()
}
