use crate::source_text::language::{StringKind, single};

pub fn delimited_end(text: &str, start: usize, kind: &StringKind) -> usize {
    let mut at = start;
    let mut depth: i64 = 0;
    while at < text.len() {
        let rest = &text[at..];
        let character = rest.chars().next().unwrap_or_default();
        if depth > 0 {
            if character == '\n' && !kind.multiline {
                return at;
            }
            depth += i64::from(character == '{') - i64::from(character == '}');
            at = match character {
                '\'' | '"' | '`' => nested_end(text, at, character),
                _ => at + character.len_utf8(),
            };
            continue;
        }
        if character == '\\' && kind.escapes {
            at = after_escape(text, at);
            continue;
        }
        if rest.starts_with(kind.close) {
            return at + kind.close.len();
        }
        if character == '\n' && !kind.multiline {
            return at;
        }
        let opens = kind.interpolation.filter(|opener| rest.starts_with(opener));
        let doubled = kind.doubled_braces && rest.starts_with("{{");
        depth = i64::from(opens.is_some() && !doubled);
        at += match opens {
            Some(opener) => opener.len() + usize::from(doubled),
            None => character.len_utf8(),
        };
    }
    text.len()
}

fn after_escape(text: &str, at: usize) -> usize {
    let next = text[at + 1..].chars().next();
    at + 1 + next.map_or(1, char::len_utf8)
}

fn nested_end(text: &str, at: usize, quote: char) -> usize {
    let close = match quote {
        '\'' => "'",
        '"' => "\"",
        _ => "`",
    };
    let mut kind = single(close);
    if quote == '`' {
        kind.multiline = true;
        kind.interpolation = Some("${");
    }
    delimited_end(text, at + 1, &kind)
}

fn unescaped_quotes(body: &str) -> String {
    let mut found = String::with_capacity(body.len());
    let mut characters = body.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            found.push(character);
            continue;
        }
        match characters.next() {
            Some(quote @ ('"' | '\'')) => found.push(quote),
            Some(other) => found.extend(['\\', other]),
            None => found.push('\\'),
        }
    }
    found
}

pub fn canonical(raw: &str, prefix: &str, opener: &str, kind: &StringKind) -> String {
    let start = prefix.len() + opener.len();
    let terminated = raw.len() >= start + kind.close.len() && raw.ends_with(kind.close);
    let end = if terminated {
        raw.len() - kind.close.len()
    } else {
        raw.len()
    };
    let body = &raw[start.min(end)..end];
    let quote = if kind.block { "\"\"\"" } else { "\"" };
    let lower = prefix.to_lowercase();
    let value = match kind.block || lower.contains('r') {
        true => body.to_string(),
        false => unescaped_quotes(body),
    };
    let mut letters: Vec<char> = lower.chars().filter(|letter| *letter != 'u').collect();
    letters.sort_unstable();
    let letters: String = letters.into_iter().collect();
    format!("{letters}{quote}{value}{}", if terminated { quote } else { "\0" })
}
