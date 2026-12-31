//! Whether Javadoc refers to a type, as `{@link}` and `@see` do. Where a comment is not plainly well formed, the
//! answer is left open.
use crate::java::formatter::syntax::{is_primitive, is_reserved};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mention {
    None,
    Unsure,
    Reference,
}

/// What a tag may refer to.
#[derive(Clone, Copy)]
enum Kind {
    Any,
    Type,
    Member,
}

/// Whether a reference has a word of the language where a name goes; only parameters may be primitive.
fn has_keyword(of_type: &str, member: &str) -> bool {
    let words = |text: &str, reads: fn(&str) -> bool| text.split(|sign| !is_word_part(sign)).any(reads);
    let (name, parameters) = member.split_at(member.find('(').unwrap_or(member.len()));
    let is_keyword = |word: &str| is_reserved(word) && !is_primitive(word);
    words(of_type, is_reserved) || words(name, is_reserved) || words(parameters, is_keyword)
}

/// Whether a comment has signs that change where its lines or words end.
fn is_uncertain(comment: &str) -> bool {
    comment.contains("\\u") || comment.replace("\r\n", "").contains('\r')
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

    /// Reads no further.
    fn leave(&mut self) {
        self.unread(self.rest);
        self.rest = "";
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

    fn reference(&mut self, kind: Kind) {
        static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
            let space = r"[ \t\n\x0B\x0C\r]";
            let name = r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*";
            let of_type = format!(r"{name}(?:<{space}*{name}(?:{space}*,{space}*{name})*{space}*>)?(?:\[\])*");
            let parameter = format!(r"{of_type}(?:\.\.\.)?(?:{space}+[A-Za-z_$][\w$]*)?");
            let parameters = format!(r"{parameter}(?:{space}*,{space}*{parameter})*");
            let member = format!(r"#[A-Za-z_$][\w$]*(?:\({space}*(?:{parameters})?{space}*\))?");
            Regex::new(&format!(r"^(?:{of_type}(?:{member})?|{member})(?:$|{space}|}})")).expect("pattern")
        });
        static FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.\w$]+|#\w+").expect("pattern"));
        self.skip_space();
        let shape = SHAPE.find(self.rest).map_or("", |shape| shape.as_str());
        let text = shape.trim_end_matches(|sign: char| sign.is_ascii_whitespace() || sign == '}');
        let (of_type, member) = text.split_at(text.find('#').unwrap_or(text.len()));
        let is_whole = match kind {
            Kind::Any => true,
            Kind::Type => member.is_empty(),
            Kind::Member => !member.is_empty() && self.rest[text.len()..].trim().is_empty(),
        };
        if text.is_empty() || !is_whole || has_keyword(of_type, member) {
            self.leave();
            return;
        }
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
                self.reference(Kind::Any);
                self.text(false);
            }
            "value" => {
                self.skip_space();
                if self.rest.starts_with('%') {
                    self.unread(self.rest);
                } else if !self.rest.is_empty() {
                    self.reference(Kind::Member);
                }
            }
            "code" | "literal" | "docRoot" => {}
            "snippet" | "inheritDoc" | "index" | "systemProperty" | "summary" | "return" | "" => self.unread(self.rest),
            word if word.bytes().all(|sign| sign.is_ascii_alphanumeric()) => self.text(false),
            _ => {
                self.rest = &start[..start.len() - behind.len() - 1];
                self.leave();
            }
        }
        self.rest = behind;
    }

    fn block_tag(&mut self) {
        self.rest = &self.rest[1..];
        let start = self.rest;
        match self.word() {
            "see" => {
                let is_blank = self.rest.split('\n').next().is_none_or(|line| line.trim().is_empty());
                self.skip_space();
                let is_tag = self.rest.starts_with('@');
                if self.rest.starts_with(['"', '<']) || is_tag && !is_blank {
                    self.leave();
                } else if !is_tag && !self.rest.is_empty() {
                    self.reference(Kind::Any);
                }
            }
            "throws" | "exception" | "uses" | "provides" => self.reference(Kind::Type),
            "param" => {
                self.skip_space();
                if !self.rest.starts_with(|sign: char| is_word_part(sign) || sign == '<') {
                    self.leave();
                }
            }
            "serialField" => self.unread(self.rest.split('\n').next().unwrap_or_default()),
            word if word.bytes().all(|sign| sign.is_ascii_alphanumeric()) => {}
            _ => {
                self.rest = start;
                self.leave();
            }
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
                '<' if self.rest.starts_with("<!") || self.is_tag_with_braces() => {
                    self.leave();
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
    let mut found = match comments.iter().any(|comment| is_uncertain(comment)) {
        true => Mention::Unsure,
        false => Mention::None,
    };
    for comment in comments.iter().filter(|comment| has_word(comment, name)) {
        let text = content(comment);
        let mut reader = Reader {
            rest: &text,
            name,
            found: Mention::None,
        };
        reader.text(true);
        match reader.found {
            Mention::Reference if !is_uncertain(comment) => return Mention::Reference,
            Mention::Reference | Mention::Unsure => found = Mention::Unsure,
            Mention::None => {}
        }
    }
    found
}
