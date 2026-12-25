use tree_sitter::{Node, Tree};

#[derive(Clone)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
    pub tree: Tree,
    pub names: Names,
    /// Byte offsets in `text` of each `\n` that stands for a lone `\r` of the file as written.
    pub lone_returns: Vec<usize>,
    pub above: AttributesAbove,
}

/// For each node with attributes written right before it, comments between them skipped, their byte ranges, nearest
/// first. Read for the whole tree at once: asking tree-sitter for the siblings of one node after another walks them
/// again every time.
#[derive(Default, Clone)]
pub struct AttributesAbove(std::sync::OnceLock<std::collections::HashMap<usize, Vec<std::ops::Range<usize>>>>);

impl AttributesAbove {
    fn read(root: Node) -> std::collections::HashMap<usize, Vec<std::ops::Range<usize>>> {
        let mut found = std::collections::HashMap::new();
        let mut cursor = root.walk();
        let mut run = Vec::new();
        let mut outer = Vec::new();
        loop {
            let node = cursor.node();
            if !run.is_empty() {
                found.insert(node.id(), run.iter().rev().cloned().collect());
            }
            match node.kind() {
                "attribute_item" => run.push(node.byte_range()),
                "line_comment" | "block_comment" => {}
                _ => run.clear(),
            }
            if cursor.goto_first_child() {
                outer.push(std::mem::take(&mut run));
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return found;
                }
                run = outer.pop().unwrap_or_default();
            }
        }
    }
}

/// Names that a language reads other than as written, by byte range: a Java identifier with Unicode escapes.
#[derive(Default, Clone)]
pub struct Names(Vec<(usize, usize, String)>);

impl Names {
    pub fn new(mut names: Vec<(usize, usize, String)>) -> Names {
        names.sort_by_key(|(start, end, _)| (*start, *end));
        Names(names)
    }
    fn get(&self, start: usize, end: usize) -> Option<&str> {
        let at = self.0.binary_search_by_key(&(start, end), |(from, to, _)| (*from, *to)).ok()?;
        Some(&self.0[at].2)
    }
}

#[derive(Clone)]
pub struct Token {
    pub kind: u32,
    pub line: u32,
}

/// A source file's text as PMD and Checkstyle read it (both decode with the JDK, `super::encoding::decode_utf8`): no
/// byte order mark, bytes that are not UTF-8 become U+FFFD and every line break becomes `\n`. PMD 7.16.0 then counts lines as if the mark were still there (#2164); the engine reports the true place.
pub fn read_text(path: &std::path::Path) -> Option<String> {
    read_source(path, None).map(|(text, _)| text)
}

/// A source file's text in a character set other than UTF-8, as javac reads it: a byte order mark stays.
pub fn read_text_in(path: &std::path::Path, set: Option<super::encoding::Charset>) -> Option<String> {
    read_source(path, set).map(|(text, _)| text)
}

/// The normalized text of a file and where its lone carriage returns were (see `SourceFile::lone_returns`).
pub fn read_source(path: &std::path::Path, set: Option<super::encoding::Charset>) -> Option<(String, Vec<usize>)> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = match set {
        Some(set) => super::encoding::decode(&bytes, set),
        None => super::encoding::decode_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)),
    };
    Some(normalize(&decoded))
}

/// Every line break becomes `\n`; the offsets of the ones that were a lone `\r` are returned beside the text.
pub fn normalize(text: &str) -> (String, Vec<usize>) {
    if !text.contains('\r') {
        return (text.to_string(), Vec::new());
    }
    let mut out = String::with_capacity(text.len());
    let mut lone = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.next_if_eq(&'\n').is_none() {
                lone.push(out.len());
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    (out, lone)
}

impl SourceFile {
    pub fn attributes_above(&self, node: Node) -> Vec<&str> {
        let above = self.above.0.get_or_init(|| AttributesAbove::read(self.tree.root_node()));
        above.get(&node.id()).into_iter().flatten().map(|range| &self.text[range.clone()]).collect()
    }
    pub fn text_of(&self, node: Node) -> &str {
        if !self.names.0.is_empty() {
            if let Some(name) = self.names.get(node.start_byte(), node.end_byte()) {
                return name;
            }
        }
        &self.text[node.byte_range()]
    }
    /// The text of a byte range as the file was written: a lone `\r` is back where `text` has a `\n` for it. Checkstyle
    /// splits comment text on `\n` only, so a few of its checks see a lone `\r` as part of a line.
    pub fn as_written(&self, range: std::ops::Range<usize>) -> std::borrow::Cow<'_, str> {
        let from = self.lone_returns.partition_point(|&at| at < range.start);
        let inside: Vec<usize> = self.lone_returns[from..].iter().copied().take_while(|&at| at < range.end).collect();
        let mut text = std::borrow::Cow::Borrowed(&self.text[range.clone()]);
        if !inside.is_empty() {
            let mut owned = text.into_owned();
            for at in inside {
                owned.replace_range(at - range.start..at - range.start + 1, "\r");
            }
            text = std::borrow::Cow::Owned(owned);
        }
        text
    }
    pub fn line(&self, node: Node) -> usize {
        node.start_position().row + 1
    }
    pub fn column(&self, node: Node) -> usize {
        node.start_position().column + 1
    }
}

/// Depth-first walk over every node, named or not.
pub fn walk<'t>(root: Node<'t>, mut visit: impl FnMut(Node<'t>)) {
    let mut cursor = root.walk();
    loop {
        visit(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

pub fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

pub fn named_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub fn ancestor<'t>(node: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    let mut current = crate::engine::source::parent(node);
    while let Some(parent) = current {
        if kinds.contains(&parent.kind()) {
            return Some(parent);
        }
        current = crate::engine::source::parent(parent);
    }
    None
}

#[derive(Default)]
struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_usize(usize::from(*byte));
        }
    }
    fn write_usize(&mut self, id: usize) {
        let mixed = (self.0 ^ id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = mixed ^ (mixed >> 29);
    }
}

type Parents = std::collections::HashMap<usize, Node<'static>, std::hash::BuildHasherDefault<IdHasher>>;

/// The parents of one tree, and the inner expression of each of its parenthesized expressions found so far.
struct Table {
    root: usize,
    parents: Parents,
    unwrapped: Parents,
}

thread_local! {
    static TABLE: std::cell::RefCell<Option<Table>> = const { std::cell::RefCell::new(None) };
}

/// While it lives, `parent` answers from a table of the tree it was made for. tree-sitter finds a parent by
/// walking down from the root, which is slow for the many walks up that name and type lookups make. A table made
/// for the tree that already has one reuses it; a table for another tree stands in for it until dropped.
pub struct ParentTable {
    replaced: Option<Option<Table>>,
}

impl ParentTable {
    /// The table serves the current thread and must be dropped before the tree is.
    pub fn of(root: Node) -> ParentTable {
        if TABLE.with(|table| table.borrow().as_ref().is_some_and(|table| table.root == root.id())) {
            return ParentTable { replaced: None };
        }
        let mut parents = Parents::default();
        let mut cursor = root.walk();
        let mut above: Vec<Node> = Vec::new();
        'walk: loop {
            let node = cursor.node();
            if let Some(parent) = above.last() {
                // SAFETY: the entry is only read while the table lives, and the table is dropped before the tree.
                parents.insert(node.id(), unsafe { std::mem::transmute::<Node<'_>, Node<'static>>(*parent) });
            }
            if cursor.goto_first_child() {
                above.push(node);
                continue;
            }
            loop {
                if cursor.goto_next_sibling() {
                    break;
                }
                if !cursor.goto_parent() {
                    break 'walk;
                }
                above.pop();
            }
        }
        let made = Table { root: root.id(), parents, unwrapped: Parents::default() };
        ParentTable { replaced: Some(TABLE.with(|table| table.borrow_mut().replace(made))) }
    }
}

impl Drop for ParentTable {
    fn drop(&mut self) {
        if let Some(replaced) = self.replaced.take() {
            TABLE.with(|table| *table.borrow_mut() = replaced);
        }
    }
}

/// `parent` as a method, in place of tree-sitter's `Node::parent`, which walks down from the root on every call.
pub trait Up<'t> {
    fn up(&self) -> Option<Node<'t>>;
}

impl<'t> Up<'t> for Node<'t> {
    fn up(&self) -> Option<Node<'t>> {
        parent(*self)
    }
}

/// Climbs from `state` with `next`, which gives the answer or the state one step up. Every state passed keeps the
/// answer in `memo`, so a rule that climbs from every node of a deep tree passes each node once.
pub fn climb<K: Copy + Eq + std::hash::Hash, T: Copy>(memo: &mut std::collections::HashMap<K, T>, mut state: K, next: impl Fn(K) -> Result<T, K>) -> T {
    let mut passed = Vec::new();
    let answer = loop {
        if let Some(&known) = memo.get(&state) {
            break known;
        }
        passed.push(state);
        match next(state) {
            Ok(answer) => break answer,
            Err(up) => state = up,
        }
    };
    for state in passed {
        memo.insert(state, answer);
    }
    answer
}

/// The parent of a node, from the table of the current thread when there is one.
#[allow(clippy::disallowed_methods)]
pub fn parent<'t>(node: Node<'t>) -> Option<Node<'t>> {
    let known = TABLE.with(|table| table.borrow().as_ref().map(|table| table.parents.get(&node.id()).copied()));
    match known {
        Some(Some(parent)) => Some(parent),
        _ => node.parent(),
    }
}

/// Whether `node` is a node of the tree under `root`, as far as the table of the current thread knows: false when
/// no table of that tree is live.
pub fn in_table_of(root: Node, node: Node) -> bool {
    TABLE.with(|table| table.borrow().as_ref().is_some_and(|table| table.root == root.id() && (node.id() == root.id() || table.parents.contains_key(&node.id()))))
}

fn first_inner(node: Node) -> Option<Node> {
    named_children(node).into_iter().find(|inner| !inner.kind().ends_with("comment"))
}

/// The expression inside any number of parentheses (the innermost parenthesized expression when it holds none).
/// With a table, every parenthesized expression is looked through once, however many times it is asked about.
pub fn unparenthesized(node: Node) -> Node {
    if node.kind() != "parenthesized_expression" {
        return node;
    }
    let known = |at: Node| {
        let mine = |table: &&Table| table.parents.contains_key(&at.id());
        TABLE.with(|table| table.borrow().as_ref().filter(mine).map(|table| table.unwrapped.get(&at.id()).copied()))
    };
    let Some(cached) = known(node) else {
        let mut current = node;
        while current.kind() == "parenthesized_expression" {
            match first_inner(current) {
                Some(inner) => current = inner,
                None => break,
            }
        }
        return current;
    };
    if let Some(inner) = cached {
        return inner;
    }
    let mut passed = Vec::new();
    let mut current = node;
    while current.kind() == "parenthesized_expression" {
        if let Some(Some(inner)) = known(current) {
            current = inner;
            break;
        }
        passed.push(current.id());
        match first_inner(current) {
            Some(inner) => current = inner,
            None => break,
        }
    }
    TABLE.with(|table| {
        if let Some(table) = table.borrow_mut().as_mut() {
            // SAFETY: as for the parents, the entry is only read while the table of this tree lives.
            let found = unsafe { std::mem::transmute::<Node<'_>, Node<'static>>(current) };
            table.unwrapped.extend(passed.into_iter().map(|id| (id, found)));
        }
    });
    current
}
