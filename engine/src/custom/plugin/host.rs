//! What a plugin can ask about the file it is offered, whatever the language: the tree of node handles, the file,
//! and the semantic answers the declarative matchers use. A handle is the node's index in the file's tree.
use std::collections::{BTreeSet, HashMap};

pub struct Span {
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Unknown,
}

impl Answer {
    pub fn of(known: Option<bool>) -> Answer {
        match known {
            Some(true) => Answer::Yes,
            Some(false) => Answer::No,
            None => Answer::Unknown,
        }
    }
}

/// One file's tree as a plugin sees it. Every method that takes a node answers `None` when the handle names no
/// node of this file, which stops the call.
pub trait Tree {
    fn language(&self) -> &str;
    fn path(&self) -> &str;
    fn source(&self) -> &str;
    fn kind(&self, node: u32) -> Option<&str>;
    fn range(&self, node: u32) -> Option<(u32, u32)>;
    fn parent(&self, node: u32) -> Option<Option<u32>>;
    fn children(&self, node: u32) -> Option<Vec<u32>>;
    /// Adds the node's children to `out`, as `children` gives them.
    fn children_into(&self, node: u32, out: &mut Vec<u32>) -> Option<()> {
        out.extend(self.children(node)?);
        Some(())
    }
    /// The nodes in a field: one for a node field, the items for a list field, none when the field holds no node.
    fn field(&self, node: u32, field: &str) -> Option<Vec<u32>>;
    fn fields(&self, node: u32) -> Option<Vec<String>>;
    /// The field of its parent the node sits in.
    fn field_of(&self, node: u32) -> Option<Option<String>>;
    fn attribute(&self, node: u32, key: &str) -> Option<Option<String>>;
    /// The keys `attribute` answers for the node, for `tree --plugin-view`; plugins ask by key.
    fn attribute_keys(&self, node: u32) -> Option<Vec<String>>;
    /// The nodes under `node` of the `kinds` asked for (any kind when none is), each with its kind, in source
    /// order, not entering nodes of the kinds in `stop` (which are listed themselves when asked for); and how many
    /// nodes the walk looked at: the work it took. None when the handle names no node.
    fn descendants(
        &self,
        node: u32,
        kinds: &BTreeSet<String>,
        stop: &BTreeSet<String>,
    ) -> Option<(Vec<(u32, &str)>, usize)> {
        let (mut found, mut pending, mut scanned, mut scratch) = (Vec::new(), Vec::new(), 0, Vec::new());
        self.children_into(node, &mut scratch)?;
        pending.extend(scratch.drain(..).rev());
        while let Some(next) = pending.pop() {
            let kind = self.kind(next)?;
            scanned += 1;
            if kinds.is_empty() || kinds.contains(kind) {
                found.push((next, kind));
            }
            if !stop.contains(kind) {
                self.children_into(next, &mut scratch)?;
                pending.extend(scratch.drain(..).rev());
            }
        }
        Some((found, scanned))
    }

    fn imported_as(&self, _node: u32) -> Option<(String, String)> {
        None
    }
    fn declaration(&self, _node: u32) -> Option<u32> {
        None
    }
    fn type_is(&self, node: u32, _name: &str, _exact: bool) -> Option<Answer> {
        self.kind(node).map(|_| Answer::Unknown)
    }
    fn annotated(&self, node: u32, _name: &str) -> Option<Answer> {
        self.kind(node).map(|_| Answer::Unknown)
    }
}

/// How many different names one instance may ask for, and how many bytes they may take together.
const MOST_NAMES: usize = 65_536;
const MOST_NAME_BYTES: usize = 1 << 20;

/// Kind, field and attribute names as small numbers, so a plugin compares numbers instead of strings.
#[derive(Default)]
pub struct Names {
    ids: HashMap<String, u32>,
    texts: Vec<String>,
    bytes: usize,
}

impl Names {
    /// The number of a name, or none when the instance has asked for too many different names.
    pub fn id(&mut self, text: &str) -> Option<u32> {
        if let Some(id) = self.ids.get(text) {
            return Some(*id);
        }
        if self.texts.len() >= MOST_NAMES || self.bytes + text.len() > MOST_NAME_BYTES {
            return None;
        }
        self.bytes += text.len();
        let id = self.texts.len() as u32;
        self.ids.insert(text.to_string(), id);
        self.texts.push(text.to_string());
        Some(id)
    }

    pub fn text(&self, id: u32) -> Option<&str> {
        self.texts.get(id as usize).map(String::as_str)
    }
}

/// Line starts of a text, to turn byte offsets into lines and UTF-16 columns from 1, as findings give them.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn of(text: &str) -> Lines {
        Lines(
            std::iter::once(0)
                .chain(text.match_indices('\n').map(|(at, _)| at + 1))
                .collect(),
        )
    }

    pub fn place(&self, text: &str, byte: usize) -> (u32, u32) {
        let byte = (0..=byte.min(text.len()))
            .rev()
            .find(|at| text.is_char_boundary(*at))
            .unwrap_or(0);
        let line = self.0.partition_point(|start| *start <= byte) - 1;
        let column = text
            .get(self.0[line]..byte)
            .map_or(0, |before| before.encode_utf16().count());
        (line as u32 + 1, column as u32 + 1)
    }

    pub fn line<'t>(&self, text: &'t str, number: u32) -> Option<&'t str> {
        let index = (number as usize).checked_sub(1)?;
        let start = *self.0.get(index)?;
        let end = self.0.get(index + 1).map_or(text.len(), |next| next - 1);
        text.get(start..end).map(|line| line.trim_end_matches('\r'))
    }
}

/// What the host functions read during one call: the file's tree, its lines, and the captures of the rule's match.
pub struct Offered<'f> {
    pub tree: &'f dyn Tree,
    pub lines: &'f Lines,
    pub captures: &'f [(String, Vec<u32>)],
}

impl<'f> Offered<'f> {
    pub fn span(&self, node: u32) -> Option<Span> {
        let (start, end) = self.tree.range(node)?;
        let text = self.tree.source();
        let ((line, column), (end_line, end_column)) = (
            self.lines.place(text, start as usize),
            self.lines.place(text, end as usize),
        );
        Some(Span {
            start,
            end,
            line,
            column,
            end_line,
            end_column,
        })
    }

    pub fn text(&self, node: u32) -> Option<&'f str> {
        let (start, end) = self.tree.range(node)?;
        Some(self.tree.source().get(start as usize..end as usize).unwrap_or_default())
    }

    /// The child of the node's parent `step` places after it (or before it, when negative), in source order, and
    /// how many children the parent has: the work it took.
    pub fn sibling(&self, node: u32, step: isize) -> Option<(Option<u32>, usize)> {
        let Some(parent) = self.tree.parent(node)? else {
            return Some((None, 0));
        };
        let children = self.tree.children(parent)?;
        let at = children.iter().position(|child| *child == node)?;
        Some((
            at.checked_add_signed(step)
                .and_then(|other| children.get(other).copied()),
            children.len(),
        ))
    }

    /// The field of its parent the node sits in, and how many children the parent has: the work it took.
    pub fn field_of(&self, node: u32) -> Option<(Option<String>, usize)> {
        let field = self.tree.field_of(node)?;
        let siblings = match self.tree.parent(node)? {
            Some(parent) => self.tree.children(parent)?.len(),
            None => 0,
        };
        Some((field, siblings))
    }

    pub fn capture(&self, name: &str) -> Vec<u32> {
        self.captures
            .iter()
            .find(|(seen, _)| seen == name)
            .map(|(_, nodes)| nodes.clone())
            .unwrap_or_default()
    }
}
