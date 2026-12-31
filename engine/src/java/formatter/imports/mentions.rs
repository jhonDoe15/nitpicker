//! Whether Javadoc refers to a type, as `{@link}` and `@see` do. Where a comment is not plainly well formed, the
//! answer is left open.
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mention {
    None,
    Unsure,
    Reference,
}

fn is_word_part(sign: char) -> bool {
    sign.is_alphanumeric() || matches!(sign, '_' | '$')
}

pub fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word)
        .any(|(at, _)| !text[..at].ends_with(is_word_part) && !text[at + word.len()..].starts_with(is_word_part))
}

/// The text of a comment without its ends and the stars that start its lines.
fn content(comment: &str) -> String {
    let inner = comment
        .trim_start_matches('/')
        .trim_end_matches('/')
        .trim_end_matches('*');
    let is_blank = |sign| matches!(sign, ' ' | '\t' | '\u{c}' | '\r');
    let line = |line: &str| {
        let unspaced = line.trim_start_matches(is_blank);
        if unspaced.starts_with('*') {
            unspaced.trim_start_matches('*').to_string()
        } else {
            line.to_string()
        }
    };
    inner.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

struct Reader<'c> {
    rest: &'c str,
    name: &'c str,
    found: Mention,
}

impl<'c> Reader<'c> {
    fn note(&mut self, mention: Mention) {
        if self.found != Mention::Reference && mention != Mention::None {
            self.found = mention;
        }
    }

    /// A stretch in which a mention would be left open.
    fn unread(&mut self, text: &str) {
        if has_word(text, self.name) {
            self.note(Mention::Unsure);
        }
    }

    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(|sign: char| sign.is_ascii_whitespace());
    }

    fn word(&mut self) -> &'c str {
        let end = self
            .rest
            .find(|sign: char| sign.is_ascii_whitespace() || matches!(sign, '{' | '}' | '@'));
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        word
    }

    fn reference(&mut self) {
        static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
            let name = r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*";
            let of_type = format!(r"{name}(?:<\s*{name}(?:\s*,\s*{name})*\s*>)?(?:\[\])*");
            let parameter = format!(r"{of_type}(?:\.\.\.)?(?:\s+[A-Za-z_$][\w$]*)?");
            let member = format!(r"#[A-Za-z_$][\w$]*(?:\(\s*(?:{parameter}(?:\s*,\s*{parameter})*)?\s*\))?");
            Regex::new(&format!(r"^(?:{of_type}(?:{member})?|{member})(?:$|[\s}}])")).expect("pattern")
        });
        static FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.\w$]+|#\w+").expect("pattern"));
        self.skip_space();
        let Some(shape) = SHAPE.find(self.rest) else {
            let line = self.rest.lines().next().unwrap_or_default();
            self.unread(self.rest.split("\n@").next().unwrap_or(line));
            return;
        };
        let text = shape
            .as_str()
            .trim_end_matches(|sign: char| sign.is_ascii_whitespace() || sign == '}');
        let is_name = |part: regex::Match| part.as_str().split('.').next() == Some(self.name);
        if FIRST.find_iter(text).any(is_name) {
            self.note(if has_parameter_name(text, self.name) {
                Mention::Unsure
            } else {
                Mention::Reference
            });
        }
        self.rest = &self.rest[text.len()..];
    }

    /// Moves behind the brace that closes the tag which is open.
    fn skip_braces(&mut self) -> bool {
        let mut depth = 1;
        for (at, sign) in self.rest.char_indices() {
            match sign {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                self.rest = &self.rest[at + 1..];
                return true;
            }
        }
        false
    }

    fn inline_tag(&mut self) {
        let open = self.rest;
        self.rest = &self.rest[2..];
        let start = self.rest;
        let is_closed = self.skip_braces();
        let behind = self.rest;
        if !is_closed {
            self.unread(open);
            self.rest = "";
            return;
        }
        self.rest = &start[..start.len() - behind.len() - 1];
        match self.word() {
            "link" | "linkplain" => {
                self.reference();
                self.text(false);
            }
            "value" => {
                self.skip_space();
                if self.rest.starts_with('%') {
                    self.unread(self.rest);
                } else if !self.rest.is_empty() {
                    self.reference();
                }
            }
            "code" | "literal" | "docRoot" => {}
            "snippet" | "inheritDoc" | "index" | "systemProperty" | "summary" | "return" | "" => self.unread(self.rest),
            _ => self.text(false),
        }
        self.rest = behind;
    }

    fn block_tag(&mut self) {
        self.rest = &self.rest[1..];
        match self.word() {
            "see" => {
                self.skip_space();
                if !self.rest.starts_with(['"', '<', '@']) && !self.rest.is_empty() {
                    self.reference();
                }
            }
            "throws" | "exception" | "uses" | "provides" => self.reference(),
            "serialField" => self.unread(self.rest.split('\n').next().unwrap_or_default()),
            _ => {}
        }
    }

    fn text(&mut self, is_whole: bool) {
        let mut is_first = is_whole;
        while let Some(sign) = self.rest.chars().next() {
            let starts_line = std::mem::replace(&mut is_first, false);
            match sign {
                '\n' => is_first = is_whole,
                ' ' | '\t' | '\r' | '\u{c}' => is_first = starts_line,
                '@' if starts_line => {
                    self.block_tag();
                    continue;
                }
                '{' if self.rest.starts_with("{@") => {
                    self.inline_tag();
                    continue;
                }
                '<' if self.rest.starts_with("<!--") || self.is_tag_with_braces() => {
                    self.unread(self.rest);
                    self.rest = "";
                    return;
                }
                _ => {}
            }
            self.rest = &self.rest[sign.len_utf8()..];
        }
    }

    fn is_tag_with_braces(&self) -> bool {
        let is_tag = self.rest[1..].starts_with(|sign: char| sign.is_ascii_alphabetic());
        is_tag && self.rest.split('>').next().is_some_and(|tag| tag.contains("{@"))
    }
}

/// Whether a word stands where a parameter's name would, behind its type.
fn has_parameter_name(reference: &str, name: &str) -> bool {
    let Some((_, parameters)) = reference.split_once('(') else {
        return false;
    };
    parameters
        .split([',', ')'])
        .any(|parameter| parameter.split_whitespace().nth(1) == Some(name))
}

/// How the Javadoc comments of a file mention a name.
pub fn of(name: &str, comments: &[&str]) -> Mention {
    let mut found = Mention::None;
    for comment in comments.iter().filter(|comment| has_word(comment, name)) {
        let text = content(comment);
        let mut reader = Reader {
            rest: &text,
            name,
            found: Mention::None,
        };
        reader.text(true);
        match reader.found {
            Mention::Reference => return Mention::Reference,
            Mention::Unsure => found = Mention::Unsure,
            Mention::None => {}
        }
    }
    found
}
