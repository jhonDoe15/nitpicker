mod html;
mod inline;
mod tags;
mod text;
mod tokens;
mod unread;

pub use tokens::Tok;

#[derive(Debug, Clone)]
pub struct JNode {
    pub kind: &'static str,
    pub line: usize,
    pub col: usize,
    pub text: String,
    pub children: Vec<JNode>,
}

impl JNode {
    pub fn leaf(kind: &'static str, tok: &Tok, text: String) -> JNode {
        JNode {
            kind,
            line: tok.line,
            col: tok.col,
            text,
            children: Vec::new(),
        }
    }
    pub fn branch(kind: &'static str, children: Vec<JNode>) -> JNode {
        let (line, col) = children.first().map_or((0, 0), |first| (first.line, first.col));
        JNode {
            kind,
            line,
            col,
            text: kind.to_string(),
            children,
        }
    }
    pub fn first(&self, kind: &str) -> Option<&JNode> {
        self.children.iter().find(|child| child.kind == kind)
    }
    pub fn visit<'a>(&'a self, out: &mut impl FnMut(&'a JNode)) {
        out(self);
        for child in &self.children {
            child.visit(out);
        }
    }
}

pub struct Parsed {
    pub root: JNode,
}

/// Why a comment did not parse. `At` and the two open-construct shapes are the ones Checkstyle reports as a
/// parse error of the comment itself, so the checks answer them with its text; everything else is a comment the
/// engine cannot read the way Checkstyle does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Other,
    /// A parse error at one character: its line, its UTF-16 column and Checkstyle's wording of the error.
    At {
        line: usize,
        col: usize,
        details: String,
    },
    /// An inline tag `{@...` that the comment ends inside.
    OpenInlineTag,
    /// A `<!--` that the comment ends inside.
    OpenHtmlComment,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn parse(body: &str, line: usize, col: usize) -> Result<Parsed> {
    if unread::holds(body) {
        return Err(Error::Other);
    }
    let toks = tokens::tokens(body, line, col);
    let mut parser = Parser {
        toks: &toks,
        elements: Default::default(),
        inline: Default::default(),
        open: Default::default(),
        dropped: Default::default(),
    };
    let children = parser.javadoc()?;
    if let Some(at) = parser.dropped.get() {
        return Err(parser.dropped_error(at));
    }
    let mut root = JNode::branch("JAVADOC_CONTENT", children);
    root.line = line;
    root.col = col;
    Ok(Parsed { root })
}

pub type Element = (JNode, Vec<JNode>, usize);

pub struct Parser<'t> {
    pub toks: &'t [Tok],
    pub elements: std::cell::RefCell<std::collections::HashMap<usize, Result<Element>>>,
    pub inline: std::cell::Cell<usize>,
    /// How many balanced elements the parse is inside of, within the current inline tag or description.
    pub open: std::cell::Cell<usize>,
    /// The last character Checkstyle's lexer drops with an error. It parses on, and reports that error when the
    /// rest of the comment parses.
    pub dropped: std::cell::Cell<Option<usize>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Block,
    Element,
}

impl Parser<'_> {
    pub fn ch(&self, at: usize) -> Option<char> {
        self.toks.get(at).and_then(Tok::ch)
    }
    pub fn line_start(&self, at: usize) -> bool {
        let mut index = at;
        while index > 0 {
            index -= 1;
            match &self.toks[index] {
                tok if tok.ch().is_some_and(|c| matches!(c, ' ' | '\t' | '\u{c}')) => {}
                tok if tok.ch().is_some() => return false,
                _ => return true,
            }
        }
        true
    }
    pub fn block_tag_at(&self, at: usize) -> bool {
        self.ch(at) == Some('@') && self.line_start(at)
    }

    pub fn drop_character(&self, at: usize) {
        self.dropped.set(self.dropped.get().max(Some(at)));
    }

    /// The error names the token before the character: a word, a run of blanks or one other character.
    fn dropped_error(&self, at: usize) -> Error {
        let is_blank = |c: char| matches!(c, ' ' | '\t');
        let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.');
        let is_kept = |c: char| is_blank(c) || is_word(c) || matches!(c, '<' | '#');
        let mut end = at;
        while end > 0 && self.ch(end - 1).is_some_and(|c| !is_kept(c)) {
            end -= 1;
        }
        let run = |belongs: fn(char) -> bool| {
            (0..end)
                .rev()
                .take_while(|index| self.ch(*index).is_some_and(belongs))
                .count()
        };
        let length = run(is_blank).max(run(is_word)).max(1).min(end);
        let before: String = (end - length..end).filter_map(|index| self.ch(index)).collect();
        let (tok, c) = (&self.toks[at], self.ch(at).unwrap_or(' '));
        if matches!(c, '-' | '<') {
            return Error::Other;
        }
        Error::At {
            line: tok.line,
            col: tok.col,
            details: format!("token recognition error at: '{c}' while parsing {before}"),
        }
    }

    fn javadoc(&mut self) -> Result<Vec<JNode>> {
        let (mut nodes, mut at) = self.content(0, Stop::Block)?;
        while at < self.toks.len() {
            if !self.block_tag_at(at) {
                return Err(Error::Other);
            }
            let (tag, trailing, next) = self.block_tag(at)?;
            nodes.push(tag);
            nodes.extend(trailing);
            at = next;
        }
        Ok(nodes)
    }

    pub fn content(&self, mut at: usize, stop: Stop) -> Result<(Vec<JNode>, usize)> {
        let mut nodes = Vec::new();
        let mut text: Option<JNode> = None;
        while let Some(tok) = self.toks.get(at) {
            if let Some((inner, next)) = self.nested(at)? {
                flush(&mut text, &mut nodes);
                nodes.extend(inner);
                at = next;
                continue;
            }
            match tok.ch() {
                None => {
                    flush(&mut text, &mut nodes);
                    nodes.push(tok.node());
                }
                Some('@') if self.block_tag_at(at) => break,
                Some('}') if self.inline.get() > 0 => break,
                Some('<') if self.end_tag_at(at) => match stop {
                    Stop::Block => return Err(self.end_tag_error(at, true)),
                    Stop::Element => break,
                },
                Some(c) => push_char(&mut text, tok, c),
            }
            at += 1;
        }
        flush(&mut text, &mut nodes);
        Ok((nodes, at))
    }
}

pub fn push_char(text: &mut Option<JNode>, tok: &Tok, c: char) {
    match text {
        Some(node) => node.text.push(c),
        None => *text = Some(JNode::leaf("TEXT", tok, c.to_string())),
    }
}

pub fn flush(text: &mut Option<JNode>, nodes: &mut Vec<JNode>) {
    if let Some(node) = text.take() {
        nodes.push(node);
    }
}

pub fn blank(node: &JNode) -> bool {
    match node.kind {
        "NEWLINE" | "LEADING_ASTERISK" => true,
        "TEXT" => node.text.chars().all(|c| matches!(c, ' ' | '\t' | '\u{c}')),
        _ => false,
    }
}

/// Splits content into what stays outside the wrapper before it, the wrapped part, and what follows it.
pub fn trimmed(mut nodes: Vec<JNode>) -> (Vec<JNode>, Vec<JNode>, Vec<JNode>) {
    let lead = nodes.iter().take_while(|node| blank(node)).count();
    let rest = nodes.split_off(lead);
    let mut middle = rest;
    let keep = middle
        .iter()
        .rposition(|node| !blank(node))
        .map_or(0, |index| index + 1);
    let tail = middle.split_off(keep);
    (nodes, middle, tail)
}
