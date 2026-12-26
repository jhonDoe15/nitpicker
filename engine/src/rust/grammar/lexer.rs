//! The tokens of a Rust text with their brackets matched, without comments and white space. It reads only as much
//! as the masks need: a number may come as several tokens, and `<` and `>` are always tokens of their own.

/// Punctuation read as one token, the longer ones first.
const JOINED: &[&str] = &["::", "->", "=>", "==", "!=", "<=", "||", "&&", "|=", "..=", ".."];

pub struct Tokens<'s> {
    text: &'s str,
    spans: Vec<(usize, usize)>,
    /// For a bracket, the token of the other one.
    partner: Vec<Option<usize>>,
    /// The bracket that opens the group a token lies in directly.
    around: Vec<Option<usize>>,
}

impl<'s> Tokens<'s> {
    /// `None` when the brackets do not match.
    pub fn of(text: &'s str) -> Option<Tokens<'s>> {
        let mut spans = Vec::new();
        let mut at = 0;
        while let Some(first) = text[at..].chars().next() {
            let (length, kept) = token(&text[at..], first);
            if kept {
                spans.push((at, at + length));
            }
            at += length;
        }
        let mut tokens = Tokens {
            text,
            partner: vec![None; spans.len()],
            around: Vec::with_capacity(spans.len()),
            spans,
        };
        tokens.pair().then_some(tokens)
    }

    fn pair(&mut self) -> bool {
        let mut open: Vec<usize> = Vec::new();
        for at in 0..self.spans.len() {
            let closes = match self.at(at) {
                ")" => "(",
                "]" => "[",
                "}" => "{",
                _ => "",
            };
            if !closes.is_empty() {
                let Some(start) = open.pop().filter(|start| self.at(*start) == closes) else {
                    return false;
                };
                self.partner[start] = Some(at);
                self.partner[at] = Some(start);
            }
            self.around.push(open.last().copied());
            if matches!(self.at(at), "(" | "[" | "{") {
                open.push(at);
            }
        }
        open.is_empty()
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// The text of a token, empty past the last one.
    pub fn at(&self, token: usize) -> &'s str {
        self.spans
            .get(token)
            .map_or("", |(start, end)| &self.text[*start..*end])
    }

    /// The text of the token `back` before `token`, empty before the first one.
    pub fn before(&self, token: usize, back: usize) -> &'s str {
        token.checked_sub(back).map_or("", |before| self.at(before))
    }

    pub fn partner(&self, token: usize) -> Option<usize> {
        self.partner.get(token).copied().flatten()
    }

    pub fn around(&self, token: usize) -> Option<usize> {
        self.around.get(token).copied().flatten()
    }

    /// The bytes from the start of one token to the end of another.
    pub fn bytes(&self, first: usize, last: usize) -> std::ops::Range<usize> {
        self.spans[first].0..self.spans[last].1
    }

    pub fn is_word(&self, token: usize) -> bool {
        self.at(token).starts_with(begins_word)
    }

    /// The `>` that ends the generics a `<` opens.
    pub fn generics_end(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        let mut at = open;
        loop {
            match self.at(at) {
                "<" => depth += 1,
                ">" => depth -= 1,
                "(" | "[" | "{" => at = self.partner(at)?,
                "" | ")" | "]" | "}" | ";" => return None,
                _ => {}
            }
            if depth == 0 {
                return Some(at);
            }
            at += 1;
        }
    }

    /// The `<` that opens the generics a `>` ends.
    pub fn generics_start(&self, close: usize) -> Option<usize> {
        let mut depth = 0usize;
        let mut at = close;
        loop {
            match self.at(at) {
                ">" => depth += 1,
                "<" => depth -= 1,
                ")" | "]" | "}" => at = self.partner(at)?,
                "(" | "[" | "{" | ";" => return None,
                _ => {}
            }
            if depth == 0 {
                return Some(at);
            }
            at = at.checked_sub(1)?;
        }
    }
}

fn begins_word(letter: char) -> bool {
    letter.is_alphabetic() || letter == '_'
}

fn in_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn word(text: &str) -> usize {
    text.find(|letter| !in_word(letter)).unwrap_or(text.len())
}

/// How long the token at the start of `text` is, and whether it is one (not a comment or white space).
fn token(text: &str, first: char) -> (usize, bool) {
    if first.is_whitespace() {
        return (first.len_utf8(), false);
    }
    if text.starts_with("//") {
        return (text.find('\n').unwrap_or(text.len()), false);
    }
    if text.starts_with("/*") {
        return (block_comment(text), false);
    }
    let length = match first {
        '"' => quoted(text, '"'),
        '\'' => character(text),
        _ if in_word(first) => prefixed(text),
        _ => JOINED
            .iter()
            .find(|joined| text.starts_with(**joined))
            .map_or(first.len_utf8(), |joined| joined.len()),
    };
    (length, true)
}

fn block_comment(text: &str) -> usize {
    let (mut depth, mut at) = (0usize, 0);
    while at < text.len() {
        if text.as_bytes()[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if text.as_bytes()[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    text.len()
}

fn quoted(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, letter) in text.char_indices().skip(1) {
        if !escaped && letter == quote {
            return at + 1;
        }
        escaped = !escaped && letter == '\\';
    }
    text.len()
}

/// A character literal, or a lifetime.
fn character(text: &str) -> usize {
    let mut letters = text.chars().skip(1);
    let first = letters.next();
    if first == Some('\\') || letters.next() == Some('\'') {
        return quoted(text, '\'');
    }
    1 + word(&text[1..])
}

/// A word, or the literal it is the prefix of: `r#"..."#`, `b"..."`, `c"..."`, `b'x'`.
fn prefixed(text: &str) -> usize {
    let length = word(text);
    let (prefix, rest) = text.split_at(length);
    if matches!(prefix, "r" | "br" | "cr") {
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        if rest[hashes..].starts_with('"') {
            let end = format!("\"{}", "#".repeat(hashes));
            let from = length + hashes + 1;
            return text[from..].find(&end).map_or(text.len(), |at| from + at + end.len());
        }
        if prefix == "r" && hashes == 1 {
            return length + 1 + word(&rest[1..]);
        }
    }
    match (prefix, rest.chars().next()) {
        ("b" | "c", Some('"')) => length + quoted(rest, '"'),
        ("b", Some('\'')) => length + quoted(rest, '\''),
        _ => length,
    }
}
