use super::{Element, Error, JNode, Parser, Result, Stop, Tok, trimmed};

const VOID: &[&str] = &[
    "area", "base", "basefont", "br", "col", "frame", "hr", "img", "input", "isindex", "link", "meta", "param",
];

fn name_start(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic())
}

fn name_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')
}

struct Tag {
    nodes: Vec<JNode>,
    name: String,
    closed_itself: bool,
    next: usize,
}

impl Parser<'_> {
    pub fn start_tag_at(&self, at: usize) -> bool {
        self.ch(at) == Some('<') && name_start(self.ch(at + 1))
    }
    pub fn end_tag_at(&self, at: usize) -> bool {
        self.ch(at) == Some('<') && self.ch(at + 1) == Some('/') && name_start(self.ch(at + 2))
    }
    /// `</` that no element name follows: Checkstyle's lexer cannot make an end tag of it.
    pub fn nameless_end_at(&self, at: usize) -> bool {
        self.ch(at) == Some('<') && self.ch(at + 1) == Some('/') && !name_start(self.ch(at + 2))
    }
    /// The parse error Checkstyle reports at the `/` of an end tag it cannot place. With a name it is a stray end
    /// tag; without one the wording depends on `</>` and on whether a balanced element is open around it.
    pub fn end_tag_error(&self, at: usize, named: bool) -> Error {
        let tok = &self.toks[at + 1];
        let details = if named || self.ch(at + 2) != Some('>') {
            "no viable alternative at input '</' while parsing HTML_ELEMENT"
        } else if self.open.get() > 0 {
            "mismatched input '/>' expecting TAG_SLASH while parsing HTML_TAG_END"
        } else {
            "no viable alternative at input '</>' while parsing HTML_ELEMENT"
        };
        Error::At {
            line: tok.line,
            col: tok.col,
            details: details.to_string(),
        }
    }
    pub fn comment_at(&self, at: usize) -> bool {
        (0..4).all(|offset| self.ch(at + offset) == "<!--".chars().nth(offset))
    }
    pub fn html_at(&self, at: usize) -> bool {
        self.start_tag_at(at) || self.end_tag_at(at) || self.comment_at(at)
    }

    fn word(&self, at: usize) -> (String, usize) {
        self.run_of(at, name_part)
    }

    pub(super) fn run_of(&self, mut at: usize, belongs: fn(char) -> bool) -> (String, usize) {
        let mut run = String::new();
        while let Some(c) = self.ch(at).filter(|c| belongs(*c)) {
            run.push(c);
            at += 1;
        }
        (run, at)
    }

    fn start_tag(&self, at: usize) -> Result<Tag> {
        let mut nodes = vec![JNode::leaf("TAG_OPEN", &self.toks[at], "<".into())];
        let (name, mut next) = self.word(at + 1);
        nodes.push(JNode::leaf("TAG_NAME", &self.toks[at + 1], name.clone()));
        let mut attributes = Vec::new();
        loop {
            let mut attribute = Vec::new();
            let after = self.spaces_into(next, &mut attribute);
            match self.ch(after) {
                Some('>') => {
                    push_attributes(&mut nodes, attributes);
                    nodes.extend(attribute);
                    nodes.push(JNode::leaf("TAG_CLOSE", &self.toks[after], ">".into()));
                    return Ok(Tag {
                        nodes,
                        name,
                        closed_itself: false,
                        next: after + 1,
                    });
                }
                Some('/') if self.ch(after + 1) == Some('>') => {
                    push_attributes(&mut nodes, attributes);
                    nodes.push(JNode::leaf("TAG_SLASH_CLOSE", &self.toks[after], "/>".into()));
                    return Ok(Tag {
                        nodes,
                        name,
                        closed_itself: true,
                        next: after + 2,
                    });
                }
                Some(c) if name_start(Some(c)) => {
                    let (attr, end) = self.word(after);
                    attribute.push(JNode::leaf("TAG_ATTR_NAME", &self.toks[after], attr));
                    next = self.attribute_value(end, &mut attribute)?;
                    attributes.push(JNode::branch("HTML_ATTRIBUTE", attribute));
                }
                Some(c) if !matches!(c, '/' | '=') => {
                    self.drop_character(after);
                    nodes.extend(attribute);
                    next = after + 1;
                }
                _ => return Err(Error::Other),
            }
        }
    }

    fn attribute_value(&self, at: usize, attribute: &mut Vec<JNode>) -> Result<usize> {
        let mut spaces = Vec::new();
        let after = self.spaces_into(at, &mut spaces);
        if self.ch(after) != Some('=') {
            return Ok(at);
        }
        attribute.extend(spaces);
        attribute.push(JNode::leaf("EQUALS", &self.toks[after], "=".into()));
        let breaks = self.toks[after + 1..].iter().take_while(|tok| tok.ch().is_none());
        attribute.extend(breaks.clone().map(Tok::node));
        let start = after + 1 + breaks.count();
        let (mut value, begin) = self.run_of(start, |c| matches!(c, ' ' | '\t' | '\u{c}'));
        let end = self.value_end(begin);
        if end == begin {
            return Err(Error::Other);
        }
        for tok in &self.toks[begin..end] {
            match tok.ch() {
                Some(c) => value.push(c),
                None => value.push_str(&tok.text()),
            }
        }
        attribute.push(JNode::leaf("ATTRIBUTE_VALUE", &self.toks[start], value));
        Ok(end)
    }

    /// Where the attribute value starting at `begin` ends: after its closing quote, or at the next space or `>`.
    fn value_end(&self, begin: usize) -> usize {
        let (_, mut bare) = self.run_of(begin, |c| !c.is_whitespace() && c != '>');
        let quote = self.ch(begin).filter(|c| matches!(c, '"' | '\''));
        if quote.is_some() && bare > begin && self.ch(bare) == Some('>') && self.ch(bare - 1) == Some('/') {
            bare -= 1;
        }
        let quoted = quote.and_then(|quote| self.quoted_end(begin, quote));
        quoted.map_or(bare, |end| end.max(bare))
    }

    /// Index after the closing quote of a quoted attribute value starting at `begin`.
    /// Checkstyle lets such a value span lines but never contain `>`.
    fn quoted_end(&self, begin: usize, quote: char) -> Option<usize> {
        for index in begin + 1..self.toks.len() {
            match self.ch(index) {
                Some(c) if c == quote => return Some(index + 1),
                Some('>') => return None,
                _ => {}
            }
        }
        None
    }

    fn end_tag(&self, at: usize) -> Result<(JNode, String, usize)> {
        let mut nodes = vec![
            JNode::leaf("TAG_OPEN", &self.toks[at], "<".into()),
            JNode::leaf("TAG_SLASH", &self.toks[at + 1], "/".into()),
        ];
        let (name, next) = self.word(at + 2);
        nodes.push(JNode::leaf("TAG_NAME", &self.toks[at + 2], name.clone()));
        let after = self.spaces_into(next, &mut nodes);
        if self.ch(after) != Some('>') {
            return Err(Error::Other);
        }
        nodes.push(JNode::leaf("TAG_CLOSE", &self.toks[after], ">".into()));
        Ok((JNode::branch("HTML_TAG_END", nodes), name, after + 1))
    }

    pub fn element(&self, at: usize) -> Result<(JNode, Vec<JNode>, usize)> {
        if let Some(known) = self.elements.borrow().get(&at) {
            return known.clone();
        }
        let result = self.parse_element(at);
        self.elements.borrow_mut().insert(at, result.clone());
        result
    }

    fn parse_element(&self, at: usize) -> Result<Element> {
        let tag = self.start_tag(at)?;
        if tag.closed_itself || VOID.contains(&tag.name.to_ascii_lowercase().as_str()) {
            let parts = if tag.closed_itself {
                tag.nodes
            } else {
                vec![JNode::branch("HTML_TAG_START", tag.nodes)]
            };
            let void = JNode::branch("VOID_ELEMENT", parts);
            return Ok((JNode::branch("HTML_ELEMENT", vec![void]), Vec::new(), tag.next));
        }
        if self.balanced(tag.next, &tag.name) {
            return self.closed_element(tag);
        }
        let (plain, next) = self.plain(tag.next)?;
        let (lead, middle, mut tail) = trimmed(plain);
        let mut nodes = vec![JNode::branch("HTML_TAG_START", tag.nodes)];
        if middle.is_empty() {
            tail.splice(0..0, lead);
        } else {
            nodes.extend(lead);
            nodes.push(JNode::branch("HTML_CONTENT", middle));
        }
        Ok((JNode::branch("HTML_ELEMENT", nodes), tail, next))
    }

    fn closed_element(&self, tag: Tag) -> Result<Element> {
        self.open.set(self.open.get() + 1);
        let inside = self.content(tag.next, Stop::Element);
        self.open.set(self.open.get() - 1);
        let (children, end) = inside?;
        if !self.end_tag_at(end) {
            return Err(Error::Other);
        }
        let (end_node, _, next) = self.end_tag(end)?;
        let (lead, middle, tail) = trimmed(children);
        let mut nodes = vec![JNode::branch("HTML_TAG_START", tag.nodes)];
        nodes.extend(lead);
        if !middle.is_empty() {
            nodes.push(JNode::branch("HTML_CONTENT", middle));
        }
        nodes.extend(tail);
        nodes.push(end_node);
        Ok((JNode::branch("HTML_ELEMENT", nodes), Vec::new(), next))
    }

    /// Whether start and end tags of this name balance out after a start tag, counting `<name/>` as a start. The
    /// look-ahead gives up at the next block tag and, inside an inline tag, at the `}` that ends it. An element
    /// that balances is closed by the first end tag of any name, as Checkstyle does.
    fn balanced(&self, mut at: usize, name: &str) -> bool {
        let mut depth = 1usize;
        while at < self.toks.len() {
            if self.block_tag_at(at) || (self.inline.get() > 0 && self.ch(at) == Some('}')) {
                return false;
            }
            if self.ch(at) == Some('{') && self.ch(at + 1) == Some('@') {
                at = self.closing_brace(at);
            } else if self.comment_at(at) {
                at = self.comment_end(at);
            } else if self.start_tag_at(at) && self.word(at + 1).0.eq_ignore_ascii_case(name) {
                depth += 1;
            } else if self.end_tag_at(at) && self.word(at + 2).0.eq_ignore_ascii_case(name) {
                depth -= 1;
            }
            if depth == 0 {
                return true;
            }
            at += 1;
        }
        false
    }

    /// The brace that closes the one at `at`, else the end of the comment.
    fn closing_brace(&self, at: usize) -> usize {
        let mut open = 0usize;
        for index in at..self.toks.len() {
            match self.ch(index) {
                Some('{') => open += 1,
                Some('}') => open -= 1,
                _ => {}
            }
            if open == 0 {
                return index;
            }
        }
        self.toks.len()
    }

    /// The start of the `-->` after `at`, else the end of the comment.
    fn comment_end(&self, at: usize) -> usize {
        let ends = |at: &usize| (0..3).all(|offset| self.ch(at + offset) == "-->".chars().nth(offset));
        (at..self.toks.len()).find(ends).unwrap_or(self.toks.len())
    }
}

fn push_attributes(nodes: &mut Vec<JNode>, attributes: Vec<JNode>) {
    if !attributes.is_empty() {
        nodes.push(JNode::branch("HTML_ATTRIBUTES", attributes));
    }
}
