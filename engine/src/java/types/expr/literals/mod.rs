//! The text a string literal or text block stands for.

/// The value of a string literal or text block as written in source, quotes included.
pub fn string_value(text: &str) -> Option<String> {
    if text.len() < 2 {
        return None;
    }
    let is_block = text.starts_with("\"\"\"");
    let stripped = if is_block {
        text_block(text)?
    } else {
        text[1..text.len() - 1].to_string()
    };
    let mut value = String::new();
    let mut chars = stripped.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            value.push(c);
        } else if !is_block || chars.next_if_eq(&'\n').is_none() {
            value.push(escaped(&mut chars)?);
        }
    }
    Some(value)
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// The character of an escape after its backslash.
fn escaped(chars: &mut Chars) -> Option<char> {
    Some(match chars.next()? {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'b' => '\u{8}',
        'f' => '\u{c}',
        's' => ' ',
        'u' => unicode(chars)?,
        digit @ '0'..='7' => {
            let mut code = digit.to_digit(8)?;
            while code < 32 && chars.peek().is_some_and(|next| next.is_digit(8)) {
                code = code * 8 + chars.next()?.to_digit(8)?;
            }
            char::from_u32(code)?
        }
        other => other,
    })
}

/// The four hexadecimal digits after any number of `u`.
fn unit(chars: &mut Chars) -> Option<u32> {
    while chars.next_if_eq(&'u').is_some() {}
    u32::from_str_radix(&chars.take(4).collect::<String>(), 16).ok()
}

/// The character of a unicode escape, which is two escapes for one outside the basic plane.
fn unicode(chars: &mut Chars) -> Option<char> {
    let high = unit(chars)?;
    if !(0xD800..0xE000).contains(&high) {
        return char::from_u32(high);
    }
    let mut ahead = chars.clone();
    let is_escape = ahead.next() == Some('\\') && ahead.next() == Some('u');
    let low = is_escape.then(|| unit(&mut ahead)).flatten();
    match low.filter(|low| high < 0xDC00 && (0xDC00..0xE000).contains(low)) {
        Some(low) => {
            *chars = ahead;
            char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))
        }
        None => Some(char::REPLACEMENT_CHARACTER),
    }
}

/// `Character.isWhitespace`, which a text block's indentation is made of: no-break spaces are content.
fn is_java_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1c}'..=' ')
        || (c.is_whitespace() && c > '\u{85}' && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
}

/// The content of a text block before escapes: the shared indentation and the trailing blanks of each line are dropped.
fn text_block(text: &str) -> Option<String> {
    let inner = text.strip_prefix("\"\"\"")?.strip_suffix("\"\"\"")?;
    let inner = inner.replace("\r\n", "\n");
    let (_, content) = inner.split_once('\n')?;
    let lines: Vec<&str> = content.split('\n').collect();
    let last = lines.len() - 1;
    let blank = |line: &str| line.chars().all(is_java_space);
    let indent = lines
        .iter()
        .enumerate()
        .filter(|(at, line)| *at == last || !blank(line))
        .map(|(_, line)| line.chars().take_while(|c| is_java_space(*c)).count())
        .min()
        .unwrap_or(0);
    let cut: Vec<&str> = lines
        .iter()
        .map(|line| {
            let kept = line.char_indices().nth(indent).map_or("", |(at, _)| &line[at..]);
            if blank(line) {
                ""
            } else {
                kept.trim_end_matches(is_java_space)
            }
        })
        .collect();
    Some(cut.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::text_block;

    #[test]
    fn indentation_is_counted_in_java_white_space_characters() {
        let block = "\"\"\"\n\u{2003}\u{2003}one\n\u{2003} two\n\u{2003}\u{2003}\"\"\"";
        assert_eq!(text_block(block).as_deref(), Some("one\ntwo\n"));
        assert_eq!(text_block("\"\"\"\n  \u{a0}a \n  \"\"\"").as_deref(), Some("\u{a0}a\n"));
    }
}
