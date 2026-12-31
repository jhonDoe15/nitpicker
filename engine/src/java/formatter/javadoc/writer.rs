use super::WIDTH;
use super::token::{Kind, Token};
use crate::java::formatter::input::newlines;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gap {
    None,
    Space,
    Newline,
    BlankLine,
}

pub struct Writer {
    pub text: String,
    column: usize,
    /// Inside an item of the innermost list.
    is_in_item: bool,
    is_in_footer: bool,
    items: usize,
    lists: usize,
    /// The open lists, counted only once their tag is written.
    written_lists: usize,
    left: i64,
    is_at_start: bool,
    gap: Gap,
    strip_begin: Option<Token>,
    strip_indent: usize,
    has_content: bool,
}

/// The tag without its attributes' space, as `<p>` for `<P >`.
fn plain(token: &Token, plain: &str) -> Token {
    let name = token.text.trim_start_matches('<');
    let rest = name.trim_start_matches(|sign: char| sign.is_ascii_alphanumeric() || sign == '_');
    let is_space = |sign| matches!(sign, ' ' | '\t'..='\r');
    let rest = rest.trim_start_matches(is_space);
    let rest = rest.strip_prefix('/').unwrap_or(rest).trim_start_matches(is_space);
    Token {
        kind: token.kind,
        text: if rest == ">" {
            plain.to_string()
        } else {
            token.text.clone()
        },
    }
}

impl Writer {
    pub fn new(column: usize) -> Self {
        Self {
            text: String::new(),
            column,
            is_in_item: false,
            is_in_footer: false,
            items: 0,
            lists: 0,
            written_lists: 0,
            left: 0,
            is_at_start: false,
            gap: Gap::None,
            strip_begin: None,
            strip_indent: 0,
            has_content: false,
        }
    }

    pub fn write(&mut self, token: &Token) {
        match token.kind {
            Kind::Begin => {
                self.text.push_str("/**");
                self.newline(true);
            }
            Kind::End => {
                self.text.push('\n');
                self.spaces(self.column + 1);
                self.text.push_str("*/");
            }
            Kind::FooterTag => self.footer_tag(token),
            Kind::ListOpen => self.list_open(token),
            Kind::ListClose => self.list_close(token),
            Kind::ItemOpen => self.item_open(token),
            Kind::SnippetBegin | Kind::HeaderOpen | Kind::PreOpen | Kind::TableOpen => {
                self.between(Gap::BlankLine, token, Gap::None);
            }
            Kind::SnippetEnd | Kind::HeaderClose | Kind::PreClose | Kind::TableClose => {
                self.between(Gap::None, token, Gap::BlankLine);
            }
            Kind::Quote => self.between(Gap::BlankLine, token, Gap::BlankLine),
            Kind::ParagraphOpen if self.has_content => self.between(Gap::BlankLine, &plain(token, "<p>"), Gap::None),
            Kind::CodeOpen | Kind::CodeClose | Kind::Literal => self.token(token),
            Kind::StripBegin => self.strip_begin = Some(token.clone()),
            Kind::StripEnd => {
                self.newline(false);
                self.spaces(self.strip_indent);
                self.between(Gap::None, token, Gap::Newline);
            }
            Kind::Comment => self.between(Gap::Newline, token, Gap::Newline),
            Kind::LineBreak => self.between(Gap::None, &plain(token, "<br>"), Gap::Newline),
            Kind::Space => self.request(Gap::Space),
            Kind::ForcedNewline => self.newline(false),
            Kind::ParagraphOpen | Kind::ParagraphClose | Kind::ItemClose | Kind::OptionalBreak => {}
        }
    }

    fn between(&mut self, before: Gap, token: &Token, after: Gap) {
        self.request(before);
        self.token(token);
        self.request(after);
    }

    fn footer_tag(&mut self, token: &Token) {
        self.is_in_item = false;
        self.items = 0;
        self.lists = 0;
        self.written_lists = 0;
        if self.has_content && self.is_in_footer {
            self.is_in_footer = false;
            self.request(Gap::Newline);
        } else if self.has_content {
            self.request(Gap::BlankLine);
        }
        self.token(token);
        self.is_in_footer = true;
    }

    fn list_open(&mut self, token: &Token) {
        self.between(Gap::BlankLine, token, Gap::Newline);
        self.is_in_item = false;
        self.lists += 1;
        self.written_lists += 1;
    }

    fn list_close(&mut self, token: &Token) {
        self.items = self.items.saturating_sub(1);
        self.lists = self.lists.saturating_sub(1);
        self.between(Gap::Newline, token, Gap::BlankLine);
        self.written_lists = self.written_lists.saturating_sub(1);
    }

    fn item_open(&mut self, token: &Token) {
        if self.is_in_item {
            self.items = self.items.saturating_sub(1);
        }
        self.between(Gap::Newline, token, Gap::None);
        self.is_in_item = true;
        self.items += 1;
    }

    fn request(&mut self, gap: Gap) {
        self.gap = self.gap.max(gap);
    }

    fn token(&mut self, token: &Token) {
        if self.strip_begin.is_some() {
            self.request(Gap::Newline);
        }
        if self.gap == Gap::BlankLine && (self.written_lists > 0 || self.is_in_footer) {
            self.gap = Gap::Newline;
        }
        if self.gap == Gap::BlankLine {
            self.text.push('\n');
            self.spaces(self.column + 1);
            self.text.push('*');
        }
        if self.gap >= Gap::Newline {
            self.newline(true);
            self.gap = Gap::None;
        }
        let is_spaced = self.gap == Gap::Space;
        let length = i64::try_from(newlines::width(&token.text)).unwrap_or(i64::MAX - 1);
        if !self.is_at_start && length + i64::from(is_spaced) > self.left {
            self.newline(true);
        }
        if !self.is_at_start && is_spaced {
            self.text.push(' ');
            self.left -= 1;
        }
        if let Some(strip_begin) = self.strip_begin.take() {
            self.text.push_str(&strip_begin.text);
            self.strip_indent = self.indent();
            self.request(Gap::Newline);
            self.token(token);
            return;
        }
        self.text.push_str(&token.text);
        if !matches!(token.kind, Kind::ItemOpen | Kind::ParagraphOpen | Kind::HeaderOpen) {
            self.is_at_start = false;
        }
        self.left -= length;
        self.gap = Gap::None;
        self.has_content = true;
    }

    fn newline(&mut self, is_indented: bool) {
        self.text.push('\n');
        self.spaces(self.column + 1);
        self.text.push_str("* ");
        let indent = if is_indented { self.indent() } else { 0 };
        self.spaces(indent);
        let taken = i64::try_from(self.column + 3 + indent).unwrap_or(i64::MAX);
        self.left = i64::try_from(WIDTH).unwrap_or(0) - taken;
        self.is_at_start = true;
    }

    fn indent(&self) -> usize {
        self.items * 4 + self.lists * 2 + usize::from(self.is_in_footer) * 4
    }

    fn spaces(&mut self, count: usize) {
        self.text.extend(std::iter::repeat_n(' ', count));
    }
}
