mod snippet;

use super::{Error, JNode, Parser, Result, flush, push_char};

impl Parser<'_> {
    pub fn inline_tag(&self, at: usize) -> Result<(JNode, usize)> {
        self.inline.set(self.inline.get() + 1);
        let open = self.open.replace(0);
        let result = self.inline_tag_inside(at);
        self.open.set(open);
        self.inline.set(self.inline.get() - 1);
        result
    }

    fn inline_tag_inside(&self, at: usize) -> Result<(JNode, usize)> {
        let belongs = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-');
        let (name, index) = self.run_of(at + 2, belongs);
        if name.is_empty() {
            return Err(Error::Other);
        }
        let mut nodes = vec![JNode::leaf("JAVADOC_INLINE_TAG_START", &self.toks[at], "{@".into())];
        if name != "snippet" {
            nodes.push(JNode::leaf("TAG_NAME", &self.toks[at + 2], name.clone()));
        }
        let (kind, index) = match name.as_str() {
            "code" => ("CODE_INLINE_TAG", self.raw_text(index, &mut nodes)?),
            "literal" => ("LITERAL_INLINE_TAG", self.raw_text(index, &mut nodes)?),
            "link" => ("LINK_INLINE_TAG", self.link(index, &mut nodes)?),
            "linkplain" => ("LINKPLAIN_INLINE_TAG", self.link(index, &mut nodes)?),
            "value" => ("VALUE_INLINE_TAG", self.value(index, &mut nodes)?),
            "snippet" => ("SNIPPET_INLINE_TAG", self.snippet(index, &mut nodes)?),
            "inheritDoc" => ("INHERIT_DOC_INLINE_TAG", index),
            _ => ("CUSTOM_INLINE_TAG", self.description(index, &mut nodes, true)?),
        };
        if self.ch(index) != Some('}') {
            return Err(if index >= self.toks.len() {
                Error::OpenInlineTag
            } else {
                Error::Other
            });
        }
        nodes.push(JNode::leaf("JAVADOC_INLINE_TAG_END", &self.toks[index], "}".into()));
        let tag = JNode::branch(kind, nodes);
        Ok((JNode::branch("JAVADOC_INLINE_TAG", vec![tag]), index + 1))
    }

    fn link(&self, at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let start = self.spaces_into(at, nodes);
        if self.ch(start) == Some('}') {
            return Err(Error::Other);
        }
        let (reference, next) = self.reference(start)?;
        nodes.push(reference);
        self.description(next, nodes, false)
    }

    fn value(&self, at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let start = self.spaces_into(at, nodes);
        if self.ch(start) == Some('}') {
            return Ok(start);
        }
        let (reference, next) = self.reference(start)?;
        nodes.push(reference);
        let end = self.spaces_into(next, nodes);
        if self.ch(end) != Some('}') {
            return Err(self.after_value(end));
        }
        Ok(end)
    }

    fn raw_text(&self, mut at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let mut depth = 0usize;
        let mut text = None;
        loop {
            let Some(tok) = self.toks.get(at) else {
                return Err(Error::OpenInlineTag);
            };
            match tok.ch() {
                Some('}') if depth == 0 => break,
                Some(c) => {
                    if c == '{' {
                        depth += 1;
                    } else if c == '}' {
                        depth -= 1;
                    }
                    push_char(&mut text, tok, c);
                }
                None => {
                    flush(&mut text, nodes);
                    nodes.push(tok.node());
                }
            }
            at += 1;
        }
        flush(&mut text, nodes);
        Ok(at)
    }

    pub fn spaces_into(&self, mut at: usize, nodes: &mut Vec<JNode>) -> usize {
        let mut text = None;
        while at < self.toks.len() {
            match self.toks[at].ch() {
                Some(c) if matches!(c, ' ' | '\t' | '\u{c}') => push_char(&mut text, &self.toks[at], c),
                Some(_) => break,
                None => {
                    flush(&mut text, nodes);
                    nodes.push(self.toks[at].node());
                }
            }
            at += 1;
        }
        flush(&mut text, nodes);
        at
    }

    /// Text up to the first closing brace of an inline tag, wrapped in DESCRIPTION. A bare `{` does not nest:
    /// it is text in a custom tag and an irregular Checkstyle error (fallback) in link and linkplain.
    fn description(&self, mut at: usize, nodes: &mut Vec<JNode>, custom: bool) -> Result<usize> {
        let mut items = Vec::new();
        let mut text = None;
        loop {
            let tok = self.toks.get(at).ok_or(Error::OpenInlineTag)?;
            if let Some((inner, next)) = self.nested(at)? {
                flush(&mut text, &mut items);
                items.extend(inner);
                at = next;
                continue;
            }
            match tok.ch() {
                Some('}') => break,
                Some('<') if self.end_tag_at(at) => return Err(self.end_tag_error(at, true)),
                Some('{') if !custom => return Err(Error::Other),
                Some(c) => push_char(&mut text, tok, c),
                None => {
                    flush(&mut text, &mut items);
                    items.push(tok.node());
                }
            }
            at += 1;
        }
        flush(&mut text, &mut items);
        let lead = items
            .iter()
            .take_while(|node| matches!(node.kind, "NEWLINE" | "LEADING_ASTERISK"))
            .count();
        let rest = items.split_off(lead);
        nodes.extend(items);
        if !rest.is_empty() {
            nodes.push(JNode::branch("DESCRIPTION", rest));
        }
        Ok(at)
    }

    /// The inline tag, HTML comment or HTML element that starts here, and where it ends.
    pub fn nested(&self, at: usize) -> Result<Option<(Vec<JNode>, usize)>> {
        let one = |(node, next)| Some((vec![node], next));
        match self.ch(at) {
            Some('{') if self.ch(at + 1) == Some('@') => self.inline_tag(at).map(one),
            Some('<') if self.nameless_end_at(at) => Err(self.end_tag_error(at, false)),
            Some('<') if self.comment_at(at) => self.html_comment(at).map(one),
            Some('<') if self.start_tag_at(at) => {
                let (node, mut nodes, next) = self.element(at)?;
                nodes.insert(0, node);
                Ok(Some((nodes, next)))
            }
            _ => Ok(None),
        }
    }

    /// Checkstyle's error for text after the reference of `{@value}`: it names the first word of the text,
    /// ignoring one `<` and one `/`. Shapes without such a word have irregular wording and fall back.
    fn after_value(&self, mut at: usize) -> Error {
        loop {
            match self.toks.get(at) {
                Some(tok) if tok.ch().is_none() => at += 1,
                Some(tok) if matches!(tok.ch(), Some(' ' | '\t' | '\u{c}')) => at += 1,
                _ => break,
            }
        }
        let mut word = at;
        if self.ch(word) == Some('<') {
            word += 1;
        }
        if self.ch(word) == Some('/') {
            word += 1;
        }
        while matches!(self.ch(word), Some(' ' | '\t')) {
            word += 1;
        }
        let mut end = word;
        while self.ch(end).is_some_and(|c| c.is_ascii_alphanumeric() || c == '.') {
            end += 1;
        }
        let boundary = end >= self.toks.len()
            || self.toks[end].ch().is_none()
            || matches!(self.ch(end), Some(' ' | '\t' | '>' | '}'));
        if end == word || !boundary {
            return Error::Other;
        }
        let text: String = (word..end).filter_map(|i| self.ch(i)).collect();
        let tok = &self.toks[word];
        Error::At {
            line: tok.line,
            col: tok.col,
            details: format!("mismatched input '{text}' expecting JAVADOC_INLINE_TAG_END while parsing INLINE_TAG"),
        }
    }
}
