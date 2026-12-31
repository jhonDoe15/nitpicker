//! Reads what `@see` and `{@link}` refer to.
use super::java_part;
use crate::java::checkstyle::javadoc::{Error, JNode, Parser, Result};

impl Parser<'_> {
    pub fn reference(&self, at: usize) -> Result<(JNode, usize)> {
        let mut nodes = Vec::new();
        let (name, mut index) = self.run_of(at, java_part);
        if !name.is_empty() {
            nodes.push(JNode::leaf("IDENTIFIER", &self.toks[at], name));
            if self.ch(index) == Some('/') {
                index = self.module_member(index, &mut nodes)?;
            }
            if self.ch(index) == Some('<') {
                let (arguments, next) = self.type_arguments(index)?;
                nodes.push(arguments);
                index = next;
            }
        }
        if self.ch(index) == Some('#') {
            nodes.push(JNode::leaf("HASH", &self.toks[index], "#".into()));
            let start = self.spaces_into(index + 1, &mut nodes);
            let (member, next) = self.member(start)?;
            nodes.push(member);
            index = next;
        }
        if self.ch(index - 1) == Some(')') {
            return Ok((JNode::branch("REFERENCE", nodes), index));
        }
        if !nodes.is_empty() {
            index = self.after_reference(index)?;
        }
        if nodes.is_empty() || self.ch(index).is_some_and(|c| !c.is_whitespace() && c != '}') {
            return Err(Error::Other);
        }
        Ok((JNode::branch("REFERENCE", nodes), index))
    }

    /// The type after the slash of `module/package.Type`.
    fn module_member(&self, slash: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let (name, end) = self.run_of(slash + 1, java_part);
        if name.is_empty() {
            return Err(Error::Other);
        }
        nodes.push(JNode::leaf("SLASH", &self.toks[slash], "/".into()));
        nodes.push(JNode::leaf("IDENTIFIER", &self.toks[slash + 1], name));
        Ok(end)
    }

    /// Skips the characters after a reference that Checkstyle's lexer drops with an error. They end the
    /// reference without starting a description, so a word after them is a parse error, like a comma or a slash.
    fn after_reference(&self, at: usize) -> Result<usize> {
        let mut end = at;
        while self.ch(end).is_some_and(|c| matches!(c, ';' | ':' | '-')) {
            self.drop_character(end);
            end += 1;
        }
        if self.ch(end) == Some('/') && self.ch(end + 1) == Some('/') {
            return Err(self.mismatched(end + 1, "/", "IDENTIFIER while parsing QUALIFIED_NAME"));
        }
        let expected = if self.inline.get() > 0 {
            "JAVADOC_INLINE_TAG_END while parsing INLINE_TAG"
        } else {
            "<EOF> while parsing JAVADOC"
        };
        if self.ch(end) == Some(',') {
            return Err(self.mismatched(end, ",", expected));
        }
        if end == at {
            return Ok(at);
        }
        let mut next = self.spaces_into(end, &mut Vec::new());
        if self.ch(next) == Some('{') && self.ch(next + 1) == Some('@') {
            next += 1;
        }
        next += usize::from(self.ch(next) == Some('@'));
        let (word, _) = self.run_of(next, java_part);
        match self.ch(next) {
            _ if !word.is_empty() => Err(self.mismatched(next, &word, expected)),
            Some('(') => Err(self.mismatched(next, "(", expected)),
            None | Some('<' | '}' | '#') => Ok(end),
            _ => Err(Error::Other),
        }
    }

    fn mismatched(&self, at: usize, found: &str, expected: &str) -> Error {
        let (line, col) = (self.toks[at].line, self.toks[at].col);
        Error::At {
            line,
            col,
            details: format!("mismatched input '{found}' expecting {expected}"),
        }
    }

    fn member(&self, at: usize) -> Result<(JNode, usize)> {
        let (member, mut index) = self.run_of(at, java_part);
        if self.ch(at) == Some('#') {
            return Err(self.mismatched(at, "#", "IDENTIFIER while parsing MEMBER_REFERENCE"));
        }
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
