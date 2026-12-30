//! The file as the ESLint rules see it: a generic table of ESTree nodes (typescript-eslint shape) in the shape oxc's
//! ESTree serializer gives them. Parentheses are not nodes here, every node knows its parent, and fields are reached
//! by name, so a rule written against ESTree translates line by line.
mod build;
mod json;
mod table;
#[cfg(test)]
mod tests;
mod text;

use crate::engine::settings;
use crate::typescript::strings::Halves;
use oxc_ast::ast::Program;
use rustc_hash::FxHashMap;
use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use table::{NONE, NodeData, Table};
use text::{kept_unescape, unescape_utf16};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    /// A string as written in JSON, with a flag for escapes still to undo.
    Text(u32, u32, bool),
    Node(u32),
    List(u32, u32),
}

impl Value {
    pub fn is_text_or_number(self) -> bool {
        matches!(self, Value::Text(..) | Value::Number(_))
    }
}

pub struct View {
    table: Table,
    /// Where the file keeps a lone surrogate half that a string holds.
    pub halves: Halves,
    /// The nodes of each type, in source order: most rules only look at one or two types.
    by_kind: FxHashMap<&'static str, Vec<u32>>,
    /// Facts the rules work out once per file and share, one of each type.
    memos: Mutex<Vec<(TypeId, Arc<dyn Any + Send + Sync>)>>,
}

impl View {
    /// The view of a parsed file. `--debug estree-view=json` reads it back from oxc's ESTree JSON text as before;
    /// `--debug estree-view=compare` builds both and names on stderr the first node where they differ.
    pub fn of(program: &Program, halves: Halves) -> View {
        let built = match settings::debug_value("estree-view") {
            Some("json") => json::read(program.to_estree_json(true, true)),
            Some("compare") => {
                let built = build::build(program);
                json::report(
                    &built,
                    &json::read(program.to_estree_json(true, true)),
                    program.source_text,
                );
                built
            }
            _ => build::build(program),
        };
        View::finished(built, halves)
    }

    /// The view of compact ESTree JSON as oxc writes it: no white space between tokens.
    #[cfg(test)]
    pub fn of_json(json: String, halves: Halves) -> View {
        View::finished(json::read(json), halves)
    }

    fn finished(mut table: Table, halves: Halves) -> View {
        table.finish(halves);
        let mut by_kind: FxHashMap<&'static str, Vec<u32>> = FxHashMap::default();
        for (index, node) in (0u32..).zip(&table.nodes) {
            if !node.kind.is_empty() {
                by_kind.entry(node.kind).or_default().push(index);
            }
        }
        View {
            table,
            halves,
            by_kind,
            memos: Mutex::new(Vec::new()),
        }
    }

    /// The fact of type `T` for this file: made by `make` the first time a rule asks, kept for the next ones.
    pub fn memo<T: Any + Send + Sync>(&self, make: impl FnOnce(&View) -> T) -> Arc<T> {
        let wanted = TypeId::of::<T>();
        let known = self
            .memos
            .lock()
            .expect("lock")
            .iter()
            .find(|(id, _)| *id == wanted)
            .map(|(_, fact)| fact.clone());
        let fact = known.unwrap_or_else(|| {
            let made: Arc<dyn Any + Send + Sync> = Arc::new(make(self));
            self.memos.lock().expect("lock").push((wanted, made.clone()));
            made
        });
        fact.downcast::<T>().expect("memo type")
    }

    pub fn program(&self) -> Node<'_> {
        Node { view: self, index: 0 }
    }

    /// How many nodes the table holds, typed or not: every index below it is a node.
    pub fn size(&self) -> u32 {
        self.table.nodes.len() as u32
    }

    pub fn at(&self, index: u32) -> Node<'_> {
        Node { view: self, index }
    }

    /// Every node that has a type, in source order of their opening.
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.table.nodes.len() as u32)
            .map(|index| Node { view: self, index })
            .filter(|node| !node.kind().is_empty())
    }

    /// Every node of one type, in source order of their opening.
    pub fn of_kind(&self, kind: &str) -> impl DoubleEndedIterator<Item = Node<'_>> + Clone {
        let found = self.by_kind.get(kind).map_or(&[][..], Vec::as_slice);
        found.iter().map(|index| self.at(*index))
    }

    fn slice(&self, start: u32, end: u32) -> &str {
        &self.table.text[start as usize..end as usize]
    }

    pub fn text(&self, value: Value) -> Option<Cow<'_, str>> {
        match value {
            Value::Text(start, end, false) => Some(Cow::Borrowed(self.slice(start, end))),
            Value::Text(start, end, true) => {
                let raw = self.slice(start, end);
                serde_json::from_str::<String>(&self.table.text[(start as usize - 1)..=(end as usize)])
                    .ok()
                    .or_else(|| kept_unescape(raw, self.halves))
                    .map(Cow::Owned)
            }
            _ => None,
        }
    }

    /// A string as UTF-16 code units; `text` holds a lone surrogate as the file's stand-in character for it.
    pub fn utf16(&self, value: Value) -> Option<Vec<u16>> {
        let Value::Text(start, end, _) = value else { return None };
        unescape_utf16(self.slice(start, end))
    }

    pub fn items(&self, value: Value) -> &[Value] {
        match value {
            Value::List(start, end) => &self.table.items[start as usize..end as usize],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub struct Node<'v> {
    pub view: &'v View,
    pub index: u32,
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<'v> Node<'v> {
    fn data(&self) -> &'v NodeData {
        &self.view.table.nodes[self.index as usize]
    }

    pub fn kind(&self) -> &'v str {
        self.data().kind
    }

    pub fn is(&self, kind: &str) -> bool {
        self.kind() == kind
    }

    pub fn start(&self) -> u32 {
        self.data().start
    }

    pub fn end(&self) -> u32 {
        self.data().end
    }

    pub fn parent(&self) -> Option<Node<'v>> {
        let parent = self.data().parent;
        (parent != NONE).then(|| self.view.at(parent))
    }

    pub fn ancestors(&self) -> impl Iterator<Item = Node<'v>> {
        std::iter::successors(self.parent(), Node::parent)
    }

    #[inline]
    pub fn get(&self, key: &str) -> Value {
        let (start, end) = self.data().fields;
        self.view.table.fields[start as usize..end as usize]
            .iter()
            .find(|field| field.key == key)
            .map_or(Value::Null, |field| field.value)
    }

    /// `node.value === null` on a typescript-estree `Literal`: the `null` literal, or a regular expression literal
    /// that `new RegExp` rejects, whose value typescript-estree leaves null. oxc gives every regular expression a null
    /// value and leaves a bigint's to its `bigint` text.
    pub fn is_null_value(&self) -> bool {
        if !self.is("Literal") || self.get("value") != Value::Null || self.has("bigint") {
            return false;
        }
        let Value::Node(at) = self.get("regex") else {
            return true;
        };
        let regex = self.view.at(at);
        !crate::typescript::js_regex::is_valid(
            &regex.text("pattern").unwrap_or_default(),
            &regex.text("flags").unwrap_or_default(),
        )
    }

    #[inline]
    pub fn has(&self, key: &str) -> bool {
        let (start, end) = self.data().fields;
        self.view.table.fields[start as usize..end as usize]
            .iter()
            .any(|field| field.key == key)
    }

    /// The field when it is a node with a type.
    #[inline]
    pub fn node(&self, key: &str) -> Option<Node<'v>> {
        match self.get(key) {
            Value::Node(index) => Some(self.view.at(index)).filter(|node| !node.kind().is_empty()),
            _ => None,
        }
    }

    /// The field as a list; holes and nulls are `None`.
    pub fn list(&self, key: &str) -> Vec<Option<Node<'v>>> {
        self.view
            .items(self.get(key))
            .iter()
            .map(|item| match item {
                Value::Node(index) => Some(self.view.at(*index)),
                _ => None,
            })
            .collect()
    }

    pub fn nodes(&self, key: &str) -> Vec<Node<'v>> {
        self.view
            .items(self.get(key))
            .iter()
            .filter_map(|item| match item {
                Value::Node(index) => Some(self.view.at(*index)),
                _ => None,
            })
            .collect()
    }

    #[inline]
    pub fn text(&self, key: &str) -> Option<Cow<'v, str>> {
        self.view.text(self.get(key))
    }

    #[inline]
    pub fn flag(&self, key: &str) -> bool {
        self.get(key) == Value::Bool(true)
    }

    /// `nodeChildren` of the ESLint helpers: every field that is a node, and the nodes of every list field, in the key
    /// order of typescript-estree's nodes (fields sorted by name, lists in order). oxc emits fields in its own order,
    /// so a rule that reports the first node found must walk this order to pick the node its JS original picks.
    pub fn children(&self) -> Vec<Node<'v>> {
        self.held().collect()
    }

    /// `children`, without gathering them.
    pub fn held(&self) -> impl DoubleEndedIterator<Item = Node<'v>> + use<'v> {
        let (start, end) = self.data().children;
        let view = self.view;
        view.table.children[start as usize..end as usize]
            .iter()
            .map(move |index| view.at(*index))
    }

    /// The node and everything under it, parents before children, in `children` order.
    pub fn descendants(&self) -> Vec<Node<'v>> {
        let mut found = Vec::new();
        let mut pending = vec![*self];
        while let Some(node) = pending.pop() {
            found.push(node);
            pending.extend(node.held().rev());
        }
        found
    }

    /// The fields of the node as written, by name.
    pub fn fields(&self) -> impl Iterator<Item = (&'v str, Value)> + use<'v> {
        let (start, end) = self.data().fields;
        let view = self.view;
        view.table.fields[start as usize..end as usize]
            .iter()
            .map(move |field| (field.key, field.value))
    }

    /// Every typed node under this one, parents before children: a node's descendants are the nodes that opened
    /// after it and before it closed.
    pub fn subtree(&self) -> impl Iterator<Item = Node<'v>> + use<'v> {
        let view = self.view;
        (self.index + 1..self.data().last)
            .map(move |index| view.at(index))
            .filter(|node| !node.kind().is_empty())
    }

    /// Whether the node or a node inside it is one of `places`, the numbers of nodes in order.
    pub fn spans_one_of(&self, places: &[u32]) -> bool {
        let from = places.partition_point(|place| *place < self.index);
        places.get(from).is_some_and(|place| *place < self.data().last)
    }

    /// `nameOf` of the ESLint helpers: the `name` of any node that has one as a string.
    #[inline]
    pub fn name(&self) -> Option<Cow<'v, str>> {
        self.text("name")
    }

    /// `contains` of the ESLint helpers: by range.
    pub fn contains(&self, other: Node) -> bool {
        self.start() <= other.start() && other.end() <= self.end()
    }
}
