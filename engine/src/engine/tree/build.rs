//! Reads the parser's tree into the list, in one walk.
use super::grammar::Grammar;
use super::{BROKEN, ERROR, EXTRA, Entry, FIELDS, MISSING, NAMED, Nodes};
use tree_sitter_library::{Node, Tree, TreeCursor};

fn rows_of(text: &[u8]) -> Vec<u32> {
    let breaks = text.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
    std::iter::once(0).chain(breaks.map(|(at, _)| at as u32 + 1)).collect()
}

/// The row of `byte`, which lies in row `from` or below.
fn row_at(rows: &[u32], from: u32, byte: u32) -> u32 {
    let below = &rows[from as usize + 1..];
    if below.first().is_none_or(|start| byte < *start) {
        return from;
    }
    from + below.partition_point(|start| *start <= byte) as u32
}

/// A place in the list or the text. The parser itself counts in 32 bits, so no file it reads goes past them.
fn short(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}

struct Walk {
    nodes: Nodes,
    /// The nodes around the current one, the root first.
    open: Vec<u32>,
    row: u32,
    broken: bool,
}

impl Walk {
    fn flags(&self, node: Node) -> u8 {
        let mut flags = if self.nodes.grammar.is_named(node.kind_id()) {
            NAMED
        } else {
            0
        };
        flags |= if node.is_extra() { EXTRA } else { 0 };
        if self.broken {
            flags |= if node.is_missing() { MISSING } else { 0 };
            flags |= if node.has_error() { BROKEN } else { 0 };
        }
        flags
    }

    fn add(&mut self, node: Node, field: u8) {
        let (start, end) = (short(node.start_byte()), short(node.end_byte()));
        let flags = self.flags(node);
        let nodes = &mut self.nodes;
        self.row = row_at(&nodes.rows, self.row, start);
        nodes.depth = nodes.depth.max(self.open.len());
        let at = short(nodes.entries.len());
        let parent = self.open.last().copied().unwrap_or(at);
        if field != 0 && nodes.entries[parent as usize].kind != ERROR {
            nodes.entries[parent as usize].flags |= FIELDS;
        }
        nodes.entries.push(Entry {
            start,
            end,
            start_row: self.row,
            end_row: row_at(&nodes.rows, self.row, end),
            parent,
            after: at + 1,
            kind: node.kind_id(),
            field,
            flags,
        });
    }

    /// Moves to the node after the one added last, and notes the end of each node it leaves.
    fn step(&mut self, cursor: &mut TreeCursor) -> bool {
        let count = short(self.nodes.entries.len());
        if cursor.goto_first_child() {
            self.open.push(count - 1);
            return true;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return false;
            }
            if let Some(closed) = self.open.pop() {
                self.nodes.entries[closed as usize].after = count;
            }
        }
        true
    }
}

pub fn flat(tree: &Tree, text: &[u8], grammar: &'static Grammar) -> Nodes {
    let root = tree.root_node();
    let nodes = Nodes {
        entries: Vec::with_capacity(root.descendant_count()),
        rows: rows_of(text),
        depth: 0,
        grammar,
    };
    let mut walk = Walk {
        nodes,
        open: Vec::new(),
        row: 0,
        broken: root.has_error(),
    };
    let mut cursor = root.walk();
    loop {
        let field = cursor.field_id().map_or(0, |id| id.get() as u8);
        walk.add(cursor.node(), field);
        if !walk.step(&mut cursor) {
            return walk.nodes;
        }
    }
}
