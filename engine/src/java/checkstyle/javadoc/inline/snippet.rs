//! Reads `{@snippet attribute="value" : body}`.
use crate::java::checkstyle::javadoc::{Error, JNode, Parser, Result};

fn name_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
}

impl Parser<'_> {
    /// The attributes, the colon and the body. A snippet with neither attributes nor a body, and one whose
    /// attributes or body Checkstyle rejects, is left to Checkstyle.
    pub(super) fn snippet(&self, at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let mut attributes = Vec::new();
        let mut index = at;
        loop {
            let mut attribute = Vec::new();
            let start = self.spaces_into(index, &mut attribute);
            if self.ch(start) == Some(':') {
                push_attributes(attributes, nodes);
                nodes.push(JNode::leaf("COLON", &self.toks[start], ":".into()));
                return self.snippet_body(start + 1, nodes);
            }
            if self.ch(start) == Some('}') && !attributes.is_empty() {
                push_attributes(attributes, nodes);
                return Ok(start);
            }
            index = self.snippet_attribute(start, &mut attribute)?;
            attributes.push(JNode::branch("SNIPPET_ATTRIBUTE", attribute));
        }
    }

    fn snippet_attribute(&self, at: usize, attribute: &mut Vec<JNode>) -> Result<usize> {
        let (name, end) = self.run_of(at, name_part);
        if name.is_empty() {
            return Err(Error::Other);
        }
        attribute.push(JNode::leaf("SNIPPET_ATTR_NAME", &self.toks[at], name));
        let equals = self.spaces_into(end, attribute);
        if self.ch(equals) != Some('=') {
            return Err(Error::Other);
        }
        attribute.push(JNode::leaf("EQUALS", &self.toks[equals], "=".into()));
        let start = self.spaces_into(equals + 1, &mut Vec::new());
        let (value, next) = match self.ch(start) {
            Some('"') => self.run_of(start + 1, |c| c != '"'),
            Some('\'') => self.run_of(start + 1, |c| c != '\''),
            _ => self.run_of(start, name_part),
        };
        let is_quoted = matches!(self.ch(start), Some('"' | '\''));
        if is_quoted && self.ch(next) != self.ch(start) || value.is_empty() {
            return Err(Error::Other);
        }
        attribute.push(JNode::leaf("ATTRIBUTE_VALUE", &self.toks[start], value));
        Ok(next + usize::from(is_quoted))
    }

    fn snippet_body(&self, at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let mut body = Vec::new();
        let end = self.raw_text(at, &mut body)?;
        if body.is_empty() {
            return Err(Error::Other);
        }
        nodes.push(JNode::branch("SNIPPET_BODY", body));
        Ok(end)
    }
}

fn push_attributes(attributes: Vec<JNode>, nodes: &mut Vec<JNode>) {
    if !attributes.is_empty() {
        nodes.push(JNode::branch("SNIPPET_ATTRIBUTES", attributes));
    }
}
