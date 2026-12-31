//! Reads a segment of a glob into a tree of groups and text.
use super::reshape::nests_freely;
use super::{Node, Part, Tree};

const DEEPEST: usize = 2;

fn is_group(c: char) -> bool {
    matches!(c, '!' | '?' | '+' | '*' | '@')
}

/// What follows a scan of text: brackets hide everything up to their end, a backslash hides one character.
#[derive(Default)]
struct Hidden {
    is_escaped: bool,
    bracket: Option<usize>,
    is_negated: bool,
}

impl Hidden {
    /// Whether the character read just before `next` is plain text here.
    fn hides(&mut self, c: char, next: usize) -> bool {
        if self.is_escaped || c == '\\' {
            self.is_escaped = !self.is_escaped;
            return true;
        }
        if let Some(start) = self.bracket {
            if next == start + 1 {
                self.is_negated |= matches!(c, '^' | '!');
            } else if c == ']' && !(next == start + 2 && self.is_negated) {
                self.bracket = None;
            }
            return true;
        }
        if c == '[' {
            (self.bracket, self.is_negated) = (Some(next), false);
        }
        c == '['
    }
}

impl Tree {
    pub(super) fn add(&mut self, kind: Option<char>, parent: Option<usize>) -> usize {
        let id = self.nodes.len();
        if kind == Some('!') && !self.is_filled {
            self.negations.push(id);
        }
        self.nodes.push(Node {
            kind,
            parent,
            place: parent.map_or(0, |parent| self.nodes[parent].parts.len()),
            parts: Vec::new(),
            is_empty_group: false,
            is_magic: kind.is_some(),
            needs_unicode: false,
        });
        id
    }

    fn push_text(&mut self, node: usize, text: &mut String) {
        if !text.is_empty() {
            self.nodes[node].parts.push(Part::Text(std::mem::take(text)));
        }
    }

    pub(super) fn read_run(&mut self, glob: &[char], node: usize) {
        let (mut at, mut text, mut hidden) = (0, String::new(), Hidden::default());
        while let Some(&c) = glob.get(at) {
            at += 1;
            if !hidden.hides(c, at) && is_group(c) && glob.get(at) == Some(&'(') {
                self.push_text(node, &mut text);
                let group = self.add(Some(c), Some(node));
                at = self.read_group(glob, group, at, 1);
                self.nodes[node].parts.push(Part::Node(group));
            } else {
                text.push(c);
            }
        }
        self.push_text(node, &mut text);
    }

    /// Reads a group whose `(` is at `start`, and answers where it ends.
    fn read_group(&mut self, glob: &[char], group: usize, start: usize, depth: usize) -> usize {
        let kind = self.nodes[group].kind.unwrap_or('@');
        let mut member = self.add(None, Some(group));
        let (mut members, mut text, mut hidden, mut at) = (Vec::new(), String::new(), Hidden::default(), start + 1);
        while let Some(&c) = glob.get(at) {
            at += 1;
            if hidden.hides(c, at) {
                text.push(c);
                continue;
            }
            let is_free = is_group(c) && nests_freely(kind, c);
            if is_group(c) && glob.get(at) == Some(&'(') && (depth <= DEEPEST || is_free) {
                self.push_text(member, &mut text);
                let inner = self.add(Some(c), Some(member));
                self.nodes[member].parts.push(Part::Node(inner));
                at = self.read_group(glob, inner, at, depth + usize::from(!is_free));
            } else if c == '|' {
                self.push_text(member, &mut text);
                members.push(Part::Node(member));
                member = self.add(None, Some(group));
            } else if c == ')' {
                self.nodes[group].is_empty_group = text.is_empty() && self.nodes[group].parts.is_empty();
                self.push_text(member, &mut text);
                members.push(Part::Node(member));
                self.nodes[group].parts = members;
                return at;
            } else {
                text.push(c);
            }
        }
        let node = &mut self.nodes[group];
        (node.kind, node.is_magic) = (None, false);
        node.parts = vec![Part::Text(glob[start - 1..].iter().collect())];
        at
    }
}
