//! Reads what `@see` and `{@link}` refer to.
use super::java_part;
use crate::java::checkstyle::javadoc::{Error, JNode, Parser, Result};

impl Parser<'_> {
    pub fn reference(&self, at: usize) -> Result<(JNode, usize)> {
        let mut nodes = Vec::new();
        let (name, mut index) = self.run_of(at, java_part);
        if !name.is_empty() {
            nodes.push(JNode::leaf("IDENTIFIER", &self.toks[at], name));
            if self.ch(index) == Some('<') {
                let (arguments, next) = self.type_arguments(index)?;
                nodes.push(arguments);
                index = next;
            }
        }
        if self.ch(index) == Some('#') {
            nodes.push(JNode::leaf("HASH", &self.toks[index], "#".into()));
            let (member, next) = self.member(index + 1)?;
            nodes.push(member);
            index = next;
        }
        if nodes.is_empty() || self.ch(index).is_some_and(|c| !c.is_whitespace() && c != '}') {
            return Err(Error::Other);
        }
        Ok((JNode::branch("REFERENCE", nodes), index))
    }

    fn member(&self, at: usize) -> Result<(JNode, usize)> {
        let (member, mut index) = self.run_of(at, java_part);
        if member.is_empty() {
            return Err(Error::Other);
        }
        let mut parts = vec![JNode::leaf("IDENTIFIER", &self.toks[at], member)];
        if self.ch(index) == Some('(') {
            parts.push(JNode::leaf("LPAREN", &self.toks[index], "(".into()));
            let start = self.spaces_into(index + 1, &mut parts);
            let (list, end) = self.parameter_types(start)?;
            if !list.is_empty() {
                parts.push(JNode::branch("PARAMETER_TYPE_LIST", list));
            }
            parts.push(JNode::leaf("RPAREN", &self.toks[end], ")".into()));
            index = end + 1;
        }
        Ok((JNode::branch("MEMBER_REFERENCE", parts), index))
    }

    /// The types up to the closing parenthesis, and where that is.
    fn parameter_types(&self, mut index: usize) -> Result<(Vec<JNode>, usize)> {
        let mut list = Vec::new();
        loop {
            let (kind, end) = self.run_of(index, |c| java_part(c) || matches!(c, '[' | ']'));
            let named = !kind.is_empty();
            if named {
                list.push(JNode::leaf("PARAMETER_TYPE", &self.toks[index], kind));
            }
            index = match self.ch(end) {
                Some(')') => return Ok((list, end)),
                Some(',') => {
                    list.push(JNode::leaf("COMMA", &self.toks[end], ",".into()));
                    self.spaces_into(end + 1, &mut list)
                }
                Some(' ' | '\t') if named => self.spaces_into(end, &mut list),
                _ => return Err(Error::Other),
            };
        }
    }

    fn type_arguments(&self, at: usize) -> Result<(JNode, usize)> {
        let mut nodes = vec![JNode::leaf("LT", &self.toks[at], "<".into())];
        let mut index = at + 1;
        loop {
            let (name, next) = self.run_of(index, java_part);
            if name.is_empty() {
                return Err(Error::Other);
            }
            let argument = JNode::leaf("IDENTIFIER", &self.toks[index], name);
            nodes.push(JNode::branch("TYPE_ARGUMENT", vec![argument]));
            index = next;
            match self.ch(index) {
                Some('>') => break,
                Some(',') => {
                    nodes.push(JNode::leaf("COMMA", &self.toks[index], ",".into()));
                    index = self.spaces_into(index + 1, &mut nodes);
                }
                _ => return Err(Error::Other),
            }
        }
        nodes.push(JNode::leaf("GT", &self.toks[index], ">".into()));
        Ok((JNode::branch("TYPE_ARGUMENTS", nodes), index + 1))
    }
}
