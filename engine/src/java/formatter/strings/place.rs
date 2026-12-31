//! Where palantir-java-format puts what it writes again.
use super::super::input::{Input, newlines};
use super::super::syntax::{Node, NodeKind};
use super::{DELIMITER, long::operands};

/// How far in the lines of a text block or a split string are.
const STEP: usize = 4;

pub struct Lines<'n, 't> {
    pub input: &'n Input<'t>,
    pub nodes: &'n [(&'n Node<'t>, usize)],
}

impl<'n, 't> Lines<'n, 't> {
    pub fn start(&self, position: usize) -> usize {
        self.input.text[..position].rfind(['\r', '\n']).map_or(0, |at| at + 1)
    }

    /// How far in a line is, up to a place in it or behind it.
    fn indent(&self, line: usize, end: usize) -> usize {
        let text = &self.input.text[line..end];
        text.find(|sign| !newlines::is_space(sign)).unwrap_or(0)
    }

    /// Where the parent of a node starts; a case and an enum constant are no nodes of their own.
    fn outer_starts(&self, at: usize) -> impl Iterator<Item = usize> {
        let (node, parent) = self.nodes[at];
        let own = match &self.nodes[parent].0.kind {
            NodeKind::Switch(_, cases) => cases.iter().map(|case| case.start).rfind(|start| *start <= node.start),
            NodeKind::Type(declared) => {
                let mut starts = declared.constants.iter().map(|constant| constant.start);
                let is_member = declared.members.iter().any(|member| member.start == node.start);
                starts.rfind(|start| *start <= node.start).filter(|_| !is_member)
            }
            _ => None,
        };
        own.into_iter().chain([self.nodes[parent].0.start])
    }

    /// The start of the outermost node around one that starts on the same line.
    pub fn first_on_line(&self, mut at: usize) -> usize {
        let mut start = self.nodes[at].0.start;
        while at != 0 {
            for outer in self.outer_starts(at) {
                if self.start(outer) != self.start(start) {
                    return start;
                }
                start = outer;
            }
            at = self.nodes[at].1;
        }
        start
    }

    /// How far in the lines of a text block go.
    pub fn block_indent(&self, at: usize) -> usize {
        let (node, parent) = self.nodes[at];
        let of = self.nodes[parent].0;
        match &of.kind {
            NodeKind::Call { arguments, .. } if arguments.iter().any(|argument| std::ptr::eq(argument, node)) => {
                let end = self.name_end(&arguments[0]);
                let line = self.start(end);
                self.shared_indent(line, end, arguments.iter())
            }
            NodeKind::Binary("+", ..) => {
                let mut top = parent;
                while matches!(self.nodes[self.nodes[top].1].0.kind, NodeKind::Binary("+", ..)) {
                    top = self.nodes[top].1;
                }
                let sum = self.nodes[top].0;
                self.shared_indent(self.start(sum.start), sum.end, operands(sum).into_iter())
            }
            _ => {
                let line = self.start(node.start);
                let indent = self.indent(line, node.end);
                indent + if line + indent + STEP > node.start { 0 } else { STEP }
            }
        }
    }

    /// The end of the name that the first argument belongs to.
    fn name_end(&self, argument: &Node) -> usize {
        let toks = &self.input.toks;
        let place = self
            .input
            .tokens
            .partition_point(|token| toks[token.tok].start < argument.start);
        let name = place.checked_sub(2).map(|at| self.input.tokens[at].tok);
        name.map_or(argument.start, |tok| toks[tok].end)
    }

    fn shared_indent<'a>(&self, line: usize, end: usize, items: impl Iterator<Item = &'a Node<'t>>) -> usize
    where
        't: 'a,
    {
        let own = self.indent(line, end);
        let further = items.filter_map(|item| {
            let start = self.start(item.start);
            let indent = self.indent(start, item.end);
            let is_behind_block =
                self.input.text[start + indent..].starts_with(DELIMITER) && item.start != start + indent;
            (start != line && !is_behind_block).then(|| indent.saturating_sub(own))
        });
        own + further.max().unwrap_or(0).max(STEP)
    }
}
