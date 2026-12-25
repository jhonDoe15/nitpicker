//! Reads the parser's tree into the list, in one walk.
use super::grammar::Grammar;
use super::{BROKEN, ERROR, EXTRA, Entry, FIELDS, MISSING, NAMED, Nodes};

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

pub fn flat(tree: &tree_sitter_library::Tree, text: &[u8], grammar: &'static Grammar) -> Nodes {
    let root = tree.root_node();
    let broken = root.has_error();
    let mut nodes = Nodes {
        entries: Vec::with_capacity(root.descendant_count()),
        rows: rows_of(text),
        depth: 0,
        grammar,
    };
    let mut cursor = root.walk();
    let mut open: Vec<u32> = Vec::new();
    let mut row = 0;
    'walk: loop {
        let node = cursor.node();
        let (start, end, kind) = (node.start_byte() as u32, node.end_byte() as u32, node.kind_id());
        let field = cursor.field_id().map_or(0, |id| id.get() as u8);
        let mut flags = if grammar.is_named(kind) { NAMED } else { 0 };
        flags |= if node.is_extra() { EXTRA } else { 0 };
        if broken {
            flags |= if node.is_missing() { MISSING } else { 0 };
            flags |= if node.has_error() { BROKEN } else { 0 };
        }
        row = row_at(&nodes.rows, row, start);
        let at = nodes.entries.len() as u32;
        nodes.depth = nodes.depth.max(open.len());
        let parent = open.last().copied().unwrap_or(at);
        if field != 0 && nodes.entries[parent as usize].kind != ERROR {
            nodes.entries[parent as usize].flags |= FIELDS;
        }
        let end_row = row_at(&nodes.rows, row, end);
        nodes.entries.push(Entry {
            start,
            end,
            start_row: row,
            end_row,
            parent,
            after: at + 1,
            kind,
            field,
            flags,
        });
        if cursor.goto_first_child() {
            open.push(at);
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
            if let Some(closed) = open.pop() {
                nodes.entries[closed as usize].after = nodes.entries.len() as u32;
            }
        }
    }
    nodes
}
