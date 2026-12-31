use super::blocks;
use super::token::{Kind, Token};

/// The signs of a word: a letter, a digit or `_`, all in ASCII.
fn word(text: &str) -> usize {
    text.find(|sign: char| !(sign.is_ascii_alphanumeric() || sign == '_'))
        .unwrap_or(text.len())
}

fn is_space(sign: char) -> bool {
    matches!(sign, ' ' | '\t'..='\r')
}

/// The spaces before a line's end, the end, and the next line's spaces and star, with one space behind it.
fn newline(text: &str) -> Option<usize> {
    let blank = |sign| matches!(sign, ' ' | '\t');
    let rest = text
        .trim_start_matches(blank)
        .strip_prefix('\n')?
        .trim_start_matches(blank);
    let is_starred = rest.starts_with('*');
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let spaced = is_starred.then(|| rest.strip_prefix(blank)).flatten();
    Some(text.len() - spaced.unwrap_or(rest).len())
}

fn footer_tag(text: &str) -> Option<usize> {
    let name = text.strip_prefix('@')?;
    if let Some(rest) = name.strip_prefix("param").filter(|rest| rest.starts_with(is_space)) {
        let variable = rest.trim_start_matches(is_space);
        let behind = variable.strip_prefix('<').map(|variable| (word(variable), variable));
        if let Some((length, variable)) = behind
            && length > 0
            && variable[length..].starts_with('>')
        {
            return Some(text.len() - variable.len() + length + 1);
        }
    }
    name.starts_with(|sign: char| sign.is_ascii_lowercase())
        .then(|| 1 + word(name))
}

fn strip_comment(text: &str, name: &str) -> Option<usize> {
    let rest = text
        .strip_prefix("<!--")?
        .trim_start_matches(is_space)
        .strip_prefix(name)?;
    let rest = rest.trim_start_matches(is_space).strip_prefix("-->")?;
    Some(text.len() - rest.len())
}

fn literal(text: &str) -> usize {
    let first = text.chars().next().map_or(0, char::len_utf8);
    let ends = |sign| matches!(sign, ' ' | '\t' | '\n' | '@' | '<' | '{' | '}' | '*');
    first + text[first..].find(ends).unwrap_or(text.len() - first)
}

/// Whether a tag closes, its name in lower case, and its length.
fn tag(text: &str) -> Option<(bool, String, usize)> {
    let inner = text.strip_prefix('<')?;
    let name = inner.strip_prefix('/').unwrap_or(inner);
    let length = word(name);
    let end = name[length..].find('>')?;
    let start = text.len() - name.len();
    (length > 0).then(|| {
        (
            start == 2,
            name[..length].to_ascii_lowercase(),
            start + length + end + 1,
        )
    })
}

#[derive(Default)]
struct Lexer {
    braces: usize,
    pre: usize,
    code: usize,
    table: usize,
    is_in_snippet: bool,
    has_text_on_line: bool,
}

impl Lexer {
    fn keeps_layout(&self) -> bool {
        self.pre > 0 || self.table > 0 || self.code > 0 || self.is_in_snippet
    }

    fn is_closed(&self) -> bool {
        self.braces == 0 && self.pre == 0 && self.table == 0 && self.code == 0
    }

    fn brace(&mut self, text: &str) -> Option<(Kind, usize)> {
        if let Some(rest) = text.strip_prefix("{@") {
            let length = word(rest);
            self.braces += 1;
            if &rest[..length] == "snippet" && self.braces == 1 {
                self.is_in_snippet = true;
                return Some((Kind::SnippetBegin, 2 + length));
            }
            return Some((Kind::Literal, 2 + length));
        }
        if text.starts_with('{') {
            self.braces += usize::from(self.braces > 0);
            return Some((Kind::Literal, 1));
        }
        if !text.starts_with('}') {
            return None;
        }
        let ends_snippet = self.is_in_snippet && self.braces == 1;
        self.is_in_snippet &= !ends_snippet;
        self.braces = self.braces.saturating_sub(1);
        Some((if ends_snippet { Kind::SnippetEnd } else { Kind::Literal }, 1))
    }

    /// The tags inside which the layout stays: the kind, or a literal inside of another.
    fn keeping_tag(&mut self, name: &str, closes: bool) -> Option<Kind> {
        let was_kept = self.keeps_layout();
        let (depth, opening, closing) = match name {
            "pre" => (&mut self.pre, Kind::PreOpen, Kind::PreClose),
            "code" => (&mut self.code, Kind::CodeOpen, Kind::CodeClose),
            "table" => (&mut self.table, Kind::TableOpen, Kind::TableClose),
            _ => return None,
        };
        if !closes {
            *depth += 1;
            return Some(if was_kept { Kind::Literal } else { opening });
        }
        *depth = depth.saturating_sub(1);
        Some(if self.keeps_layout() { Kind::Literal } else { closing })
    }

    fn next(&mut self, text: &str) -> Option<(Kind, usize)> {
        let keeps = self.keeps_layout();
        if let Some(length) = newline(text) {
            self.has_text_on_line = false;
            return Some((if keeps { Kind::ForcedNewline } else { Kind::Space }, length));
        }
        if text.starts_with([' ', '\t']) {
            return Some((if keeps { Kind::Literal } else { Kind::Space }, 1));
        }
        let is_first = !self.has_text_on_line;
        if let Some(length) = footer_tag(text).filter(|_| is_first) {
            self.has_text_on_line = true;
            return self.is_closed().then_some((Kind::FooterTag, length));
        }
        self.has_text_on_line = true;
        if let Some(found) = self.brace(text) {
            return Some(found);
        }
        if self.braces > 0 {
            return Some((Kind::Literal, literal(text)));
        }
        let Some((closes, name, length)) = tag(text) else {
            return Some(if keeps {
                (Kind::Literal, literal(text))
            } else {
                comment(text)
            });
        };
        if let Some(kind) = self.keeping_tag(&name, closes) {
            return Some((kind, length));
        }
        let kind = if keeps { None } else { tag_kind(&name, closes) };
        Some(kind.map_or_else(|| (Kind::Literal, literal(text)), |kind| (kind, length)))
    }
}

fn comment(text: &str) -> (Kind, usize) {
    if let Some(length) = strip_comment(text, "MOE:begin_intracomment_strip") {
        return (Kind::StripBegin, length);
    }
    if let Some(length) = strip_comment(text, "MOE:end_intracomment_strip") {
        return (Kind::StripEnd, length);
    }
    let end = text.strip_prefix("<!--").and_then(|rest| rest.find("-->"));
    end.map_or_else(
        || (Kind::Literal, literal(text)),
        |end| (Kind::Comment, "<!--".len() + end + "-->".len()),
    )
}

fn tag_kind(name: &str, closes: bool) -> Option<Kind> {
    let (opening, closing) = match name {
        "p" => (Kind::ParagraphOpen, Kind::ParagraphClose),
        "ul" | "ol" | "dl" => (Kind::ListOpen, Kind::ListClose),
        "li" | "dt" | "dd" => (Kind::ItemOpen, Kind::ItemClose),
        "blockquote" => (Kind::Quote, Kind::Quote),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => (Kind::HeaderOpen, Kind::HeaderClose),
        "br" if !closes => (Kind::LineBreak, Kind::LineBreak),
        _ => return None,
    };
    Some(if closes { closing } else { opening })
}

/// The tokens of a comment with its ends; nothing when a tag or brace in it stays open.
pub fn tokens(comment: &str) -> Option<Vec<Token>> {
    let inner = comment.strip_prefix("/**")?.strip_suffix("*/")?;
    let text = inner.replace("\r\n", "\n").replace('\r', "\n");
    let mut lexer = Lexer::default();
    let mut found = vec![Token::new(Kind::Begin, "/**")];
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let (kind, length) = lexer.next(rest)?;
        found.push(Token::new(kind, &rest[..length]));
        rest = &rest[length..];
    }
    if !lexer.is_closed() {
        return None;
    }
    found.push(Token::new(Kind::End, "*/"));
    Some(blocks::arranged(found))
}
