use crate::java::formatter::doc::{AsLast, Fill, Indent, Manner, Opening, ZERO};
use crate::java::formatter::syntax::{Node, NodeKind};
use crate::java::formatter::visit::Visitor;
use std::collections::HashMap;
use std::mem::{Discriminant, discriminant};

/// What two expressions share when they are of the same kind.
type Shape<'t> = (Discriminant<NodeKind<'t>>, &'static str);

fn literal_shape(text: &str) -> &'static str {
    let number = text.strip_prefix('-').unwrap_or(text).trim_start().to_ascii_lowercase();
    let is_hex = number.starts_with("0x");
    match text {
        _ if text.starts_with('"') => "string",
        _ if text.starts_with('\'') => "char",
        "null" => "null",
        "true" | "false" => "boolean",
        _ if number.ends_with('l') => "long",
        _ if number.ends_with('f') && !(is_hex && !number.contains('p')) => "float",
        _ if number.contains(if is_hex { &['.', 'p'][..] } else { &['.', 'e', 'd'][..] }) => "double",
        _ => "int",
    }
}

impl<'t> Visitor<'_, 't> {
    fn shape(&self, node: &Node<'t>) -> Shape<'t> {
        let node = match &node.kind {
            NodeKind::Unary(_, operand) | NodeKind::Postfix(_, operand) if !self.is_palantir => operand,
            _ => node,
        };
        let detail = match &node.kind {
            NodeKind::Literal => literal_shape(&self.input.text[node.start..node.end]),
            NodeKind::Binary(sign, ..) | NodeKind::Assign(sign, ..) => sign,
            NodeKind::Unary(sign, _) | NodeKind::Postfix(sign, _) => sign,
            _ => "",
        };
        (discriminant(&node.kind), detail)
    }

    /// Whether so many of the rows have the same kind of expression in a column.
    fn is_parallel(&self, rows: &[&[Node<'t>]], column: usize, at_least: usize) -> bool {
        let mut counts: HashMap<Shape<'t>, usize> = HashMap::new();
        for item in rows.iter().filter_map(|row| row.get(column)) {
            *counts.entry(self.shape(item)).or_default() += 1;
        }
        counts.values().any(|count| *count >= at_least)
    }

    /// The column an item starts at; a comment before it on the same line belongs to it.
    fn column(&self, node: &Node<'t>) -> usize {
        let Some(token) = self.input.token_at(node.start) else {
            return self.input.column(node.start);
        };
        let toks = &self.input.toks;
        let mut start = toks[token.tok].start;
        let line_start = self.input.text[..start].rfind(['\n', '\r']).map_or(0, |at| at + 1);
        for tok in token.before.iter().map(|tok| toks[*tok]) {
            if tok.start < line_start {
                break;
            }
            if tok.is_comment() {
                start = start.min(tok.start);
            }
        }
        self.input.column(start)
    }

    /// The number of columns when the text lays the items out as a table.
    pub fn tabular(&self, items: &[Node<'t>]) -> Option<usize> {
        if items.len() < 2 || !self.input.text[items[0].start..items.last()?.end].contains(['\n', '\r']) {
            return None;
        }
        let columns: Vec<usize> = items.iter().map(|item| self.column(item)).collect();
        let first = columns[0];
        let mut rows = Vec::new();
        let mut at = 0;
        while at < items.len() {
            if columns[at] != first {
                return None;
            }
            let length = 1 + columns[at + 1..].iter().take_while(|column| **column > first).count();
            rows.push(&items[at..at + length]);
            at += length;
        }
        if rows.len() < 2 || row_length(rows[0]) <= 1 {
            return None;
        }
        let width = rows[0].len();
        let is_even = self.is_parallel(&rows, 0, rows.len())
            && (1..width).all(|column| self.is_parallel(&rows, column, rows.len() / 2 + 1));
        let last = rows[rows.len() - 1].len();
        let is_ended = if rows.len() == 2 { last == width } else { last <= width };
        let is_full = rows[1..rows.len() - 1].iter().all(|row| row.len() == width);
        (is_even && is_ended && is_full).then_some(width)
    }

    pub fn arguments(&mut self, arguments: &[Node<'t>], indent: Indent) {
        self.open_arguments(arguments, indent, false);
        self.token("(");
        if arguments.len().is_multiple_of(2) && self.tabular(arguments) == Some(2) {
            self.pairs(arguments);
        } else if arguments.len() >= 2 && self.is_format_string(&arguments[0]) {
            self.builder.unified("");
            self.builder.open(ZERO);
            self.scan(&arguments[0]);
            self.token(",");
            self.builder.unified(" ");
            self.builder.open(ZERO);
            self.argument_list(&arguments[1..]);
            self.builder.close();
            self.builder.close();
        } else if !arguments.is_empty() {
            self.builder.unified("");
            self.argument_list(arguments);
        }
        self.token(")");
        self.builder.close();
    }

    fn open_arguments(&mut self, arguments: &[Node<'t>], indent: Indent, keeps_indent: bool) {
        self.builder.open(Opening {
            is_complex: arguments.len() > 1,
            ..Opening::new(indent, Manner::BreakLast { keeps_indent }, AsLast::Inner)
        });
    }

    fn pairs(&mut self, arguments: &[Node<'t>]) {
        self.builder.forced();
        self.builder.open(ZERO);
        for (at, pair) in arguments.chunks(2).enumerate() {
            if at > 0 {
                self.token(",");
                self.builder.forced();
            }
            self.builder.open(self.plus(4));
            self.list(pair, ",", Fill::Unified);
            self.builder.close();
        }
        self.builder.close();
    }

    fn argument_list(&mut self, arguments: &[Node<'t>]) {
        self.open_arguments(arguments, ZERO, true);
        let fill = if self.has_only_short(arguments) {
            Fill::Independent
        } else {
            Fill::Unified
        };
        self.list(arguments, ",", fill);
        self.builder.close();
    }

    /// Whether the expression is made of string literals only, one of which has a place for a value.
    fn is_format_string(&self, node: &Node<'t>) -> bool {
        let mut pending = vec![node];
        let mut has_place = false;
        while let Some(node) = pending.pop() {
            match &node.kind {
                NodeKind::Binary("+", left, right) => pending.extend([&**left, &**right]),
                NodeKind::Literal => {
                    let text = &self.input.text[node.start..node.end];
                    if !text.starts_with('"') {
                        return false;
                    }
                    has_place |= has_specifier(text);
                }
                _ => return false,
            }
        }
        has_place
    }

    pub fn type_arguments(&mut self, types: &[Node<'t>], indent: Indent) {
        if types.is_empty() {
            return;
        }
        self.token("<");
        self.builder.open(indent);
        self.list(types, ",", Fill::Independent);
        self.builder.close();
        self.token(">");
    }
}

fn has_specifier(text: &str) -> bool {
    let is_place = |place: &[u8]| place[0] == b'{' && place[1].is_ascii_digit() && place[2] == b'}';
    text.contains('%') || text.as_bytes().windows(3).any(is_place)
}

fn row_length(row: &[Node]) -> usize {
    let lengths = row.iter().map(|item| match &item.kind {
        NodeKind::NewArray {
            values: Some(values), ..
        } => row_length(values),
        _ => 1,
    });
    lengths.sum()
}
