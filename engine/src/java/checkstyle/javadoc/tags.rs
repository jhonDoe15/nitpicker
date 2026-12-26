mod references;

use super::{Element, Error, JNode, Parser, Result, Stop, trimmed};

fn java_part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '.')
}

fn kind_of(name: &str) -> &'static str {
    match name {
        "param" => "PARAM_BLOCK_TAG",
        "throws" => "THROWS_BLOCK_TAG",
        "exception" => "EXCEPTION_BLOCK_TAG",
        "see" => "SEE_BLOCK_TAG",
        "return" => "RETURN_BLOCK_TAG",
        "author" => "AUTHOR_BLOCK_TAG",
        "since" => "SINCE_BLOCK_TAG",
        "version" => "VERSION_BLOCK_TAG",
        "deprecated" => "DEPRECATED_BLOCK_TAG",
        "serial" => "SERIAL_BLOCK_TAG",
        "serialData" => "SERIAL_DATA_BLOCK_TAG",
        "serialField" => "SERIAL_FIELD_BLOCK_TAG",
        _ => "CUSTOM_BLOCK_TAG",
    }
}

fn block(kind: &'static str, nodes: Vec<JNode>) -> JNode {
    JNode::branch("JAVADOC_BLOCK_TAG", vec![JNode::branch(kind, nodes)])
}

/// Adds a tag's description, and gives what follows the tag.
fn described(rest: Vec<JNode>, nodes: &mut Vec<JNode>) -> Vec<JNode> {
    let (lead, middle, mut tail) = trimmed(rest);
    if middle.is_empty() {
        tail.splice(0..0, lead);
    } else {
        nodes.extend(lead);
        nodes.push(JNode::branch("DESCRIPTION", middle));
    }
    tail
}

impl Parser<'_> {
    fn blank_to_end(&self, index: usize) -> bool {
        self.toks[index..]
            .iter()
            .all(|tok| matches!(tok.ch(), None | Some(' ' | '\t' | '\u{c}')))
    }

    pub fn block_tag(&self, at: usize) -> Result<Element> {
        let (name, index) = self.block_name(at + 1)?;
        let mut nodes = vec![
            JNode::leaf("AT_SIGN", &self.toks[at], "@".into()),
            JNode::leaf("TAG_NAME", &self.toks[at + 1], name.clone()),
        ];
        let bare = matches!(name.as_str(), "param" | "throws" | "exception") && self.blank_to_end(index);
        let index = match name.as_str() {
            _ if bare => index,
            "param" => self.parameter_name(index, &mut nodes)?,
            "throws" | "exception" => {
                let start = self.spaces_into(index, &mut nodes);
                let (word, end) = self.run_of(start, java_part);
                if word.is_empty() {
                    return Err(Error::Other);
                }
                nodes.push(JNode::leaf("IDENTIFIER", &self.toks[start], word));
                end
            }
            "see" => {
                let start = self.spaces_into(index, &mut nodes);
                if self.ch(start) == Some('"') {
                    return self.see_text(start, nodes);
                }
                if self.start_tag_at(start) {
                    return self.see_element(start, nodes);
                }
                let (reference, next) = self.reference(start)?;
                nodes.push(reference);
                next
            }
            _ => index,
        };
        let (rest, next) = self.content(index, Stop::Block)?;
        let tail = described(rest, &mut nodes);
        Ok((block(kind_of(&name), nodes), tail, next))
    }

    fn block_name(&self, start: usize) -> Result<(String, usize)> {
        let (name, end) = self.run_of(start, |c| !c.is_whitespace() && !"({[<\"')]}".contains(c));
        let known = |c: char| c.is_alphanumeric() || matches!(c, '.' | ':' | '-' | '_');
        if name.is_empty() || !name.chars().all(known) {
            return Err(Error::Other);
        }
        Ok((name, end))
    }

    /// Reads the name of a parameter, or of a type parameter in angle brackets.
    fn parameter_name(&self, at: usize, nodes: &mut Vec<JNode>) -> Result<usize> {
        let start = self.spaces_into(at, nodes);
        let typed = self.ch(start) == Some('<');
        let (name, mut end) = self.run_of(start + usize::from(typed), |c| java_part(c) && c != '.');
        let mut word = if typed { format!("<{name}") } else { name };
        if typed && self.ch(end) == Some('>') {
            word.push('>');
            end += 1;
        }
        if word.is_empty() {
            return Err(Error::Other);
        }
        nodes.push(JNode::leaf("PARAMETER_NAME", &self.toks[start], word));
        Ok(end)
    }

    /// `@see "text"`: nothing else may follow the text.
    fn see_text(&self, start: usize, mut nodes: Vec<JNode>) -> Result<Element> {
        let (text, end) = self.run_of(start + 1, |c| c != '"');
        if self.ch(end).is_none() {
            return Err(Error::Other);
        }
        nodes.push(JNode::leaf("STRING_LITERAL", &self.toks[start], format!("\"{text}\"")));
        let (rest, next) = self.content(end + 1, Stop::Block)?;
        let (lead, middle, mut tail) = trimmed(rest);
        if !middle.is_empty() {
            return Err(Error::Other);
        }
        tail.splice(0..0, lead);
        Ok((block("SEE_BLOCK_TAG", nodes), tail, next))
    }

    /// `@see <a>`: Checkstyle counts what follows on the line one column further.
    fn see_element(&self, start: usize, mut nodes: Vec<JNode>) -> Result<Element> {
        let (line, col) = (self.toks[start].line, self.toks[start].col);
        let (element, trailing, next) = self.element(start)?;
        nodes.push(element);
        nodes.extend(trailing);
        let (rest, after) = self.content(next, Stop::Block)?;
        let mut tail = described(rest, &mut nodes);
        let mut tag = block("SEE_BLOCK_TAG", nodes);
        shift(&mut tag.children[0], line, col);
        for node in &mut tail {
            shift(node, line, col);
        }
        Ok((tag, tail, after))
    }
}

fn shift(node: &mut JNode, line: usize, col: usize) {
    if node.line == line && node.col >= col {
        node.col += 1;
    }
    for child in &mut node.children {
        shift(child, line, col);
    }
}
