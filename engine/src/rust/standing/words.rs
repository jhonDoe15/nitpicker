use crate::engine::source::{SourceFile, children, named_children, parent};
use crate::rust::crates::{Model, Site};
use std::cell::RefCell;
use std::collections::BTreeMap;
use tree_sitter::Node;

const PATHS: &[&str] = &["identifier", "type_identifier", "scoped_identifier", "scoped_type_identifier"];
const WHOLE: &[&str] = &[
    "token_tree",
    "macro_invocation",
    "macro_definition",
    "attribute_item",
    "inner_attribute_item",
    "use_declaration",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "lifetime",
    "label",
];
const DROPPED: &[&str] = &["line_comment", "block_comment", "visibility_modifier"];
const TYPE_ARGUMENTS: &str = "type_arguments";
const OF_ITSELF: &str = "Self::";

pub const MARK: char = '\u{1}';
pub const UNPLACED: char = '?';

#[derive(Clone, Debug, PartialEq)]
pub enum Meaning {
    Raw,
    Unplaced,
    Item { id: String, rest: String },
}

#[derive(Clone, Debug)]
pub struct Word {
    pub spelled: String,
    pub meaning: Meaning,
}

pub type Sites = BTreeMap<String, Site>;

pub struct Reader<'f> {
    pub file: &'f SourceFile,
    model: Model<'f>,
    pub sites: RefCell<Sites>,
}

type Bound<'b> = &'b dyn Fn(Node, &str) -> bool;

pub fn rendered(words: &[Word]) -> String {
    let word = |word: &Word| match &word.meaning {
        Meaning::Raw => word.spelled.clone(),
        Meaning::Unplaced => format!("{UNPLACED}{}", word.spelled),
        Meaning::Item { id, rest } => format!("{MARK}{id}{MARK}{rest}"),
    };
    words.iter().map(word).collect::<Vec<_>>().join(" ")
}

pub fn places_any(words: &[Word]) -> bool {
    words.iter().any(|word| matches!(word.meaning, Meaning::Item { .. }))
}

fn type_arguments<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    for child in named_children(node) {
        if child.kind() == TYPE_ARGUMENTS {
            found.push(child);
        } else {
            type_arguments(child, found);
        }
    }
}

fn inside(outer: Node, inner: Node) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

impl<'f> Reader<'f> {
    pub fn of(file: &'f SourceFile) -> Reader<'f> {
        Reader { file, model: Model::laid_out(file), sites: RefCell::default() }
    }

    pub fn placed(&self, node: Node) -> Option<Node<'f>> {
        let mut at = self.file.tree.root_node().descendant_for_byte_range(node.start_byte(), node.end_byte())?;
        while at.kind_id() != node.kind_id() {
            at = parent(at).filter(|outer| outer.byte_range() == node.byte_range())?;
        }
        Some(at)
    }

    pub fn words(&self, node: Node<'f>, bound: Bound) -> Vec<Word> {
        let mut words = Vec::new();
        self.read(node, bound, &mut words);
        words
    }

    fn raw(&self, node: Node, words: &mut Vec<Word>) {
        let parts = self.file.text_of(node).split_whitespace();
        words.extend(parts.map(|part| Word { spelled: part.to_string(), meaning: Meaning::Raw }));
    }

    fn read(&self, node: Node<'f>, bound: Bound, words: &mut Vec<Word>) {
        let kind = node.kind();
        if DROPPED.contains(&kind) {
            return;
        }
        let kids = children(node);
        if WHOLE.contains(&kind) {
            self.raw(node, words);
        } else if PATHS.contains(&kind) && crate::rust::crates::segments(self.file.text_of(node)).is_some() {
            self.path(node, bound, words);
        } else if kids.is_empty() {
            self.raw(node, words);
        } else {
            let name = node.child_by_field_name("name").filter(|_| kind.starts_with("scoped_"));
            for kid in kids {
                if Some(kid) == name { self.raw(kid, words) } else { self.read(kid, bound, words) }
            }
        }
    }

    fn path(&self, node: Node<'f>, bound: Bound, words: &mut Vec<Word>) {
        let written = self.file.text_of(node);
        if let Some(chosen) = written.strip_prefix(OF_ITSELF).and_then(|name| self.associated(node, name)) {
            return self.read(chosen, bound, words);
        }
        if node.kind() == "identifier" && bound(node, written) {
            return self.raw(node, words);
        }
        let mut arguments = Vec::new();
        type_arguments(node, &mut arguments);
        let spelled = crate::rust::crates::segments(written).unwrap_or_default().join("::");
        let standing = self.model.standing(node, written).filter(|found| !self.is_around(node, found.site.as_ref()));
        let meaning = standing.map_or(Meaning::Unplaced, |found| {
            let rest = found.rest.iter().map(|part| format!("::{part}")).collect();
            if let Some(site) = found.site {
                self.sites.borrow_mut().insert(found.id.clone(), site);
            }
            Meaning::Item { id: found.id, rest }
        });
        words.push(Word { spelled, meaning });
        for list in arguments {
            self.read(list, bound, words);
        }
    }

    fn associated(&self, node: Node<'f>, name: &str) -> Option<Node<'f>> {
        let mut holder = parent(node)?;
        while holder.kind() != "impl_item" {
            if holder.kind() == "type_item" {
                return None;
            }
            holder = parent(holder)?;
        }
        let items = named_children(holder.child_by_field_name("body")?);
        let named = |item: &Node| item.child_by_field_name("name").is_some_and(|found| self.file.text_of(found) == name);
        items.into_iter().find(|item| item.kind() == "type_item" && named(item))?.child_by_field_name("type")
    }

    fn is_around(&self, node: Node<'f>, site: Option<&Site>) -> bool {
        let Some(site) = site.filter(|site| site.file == crate::rust::crates::normal(self.file.path.as_ref())) else {
            return false;
        };
        let mut holder = Some(self.file.tree.root_node());
        for name in &site.within {
            holder = holder.and_then(|holder| super::alike::module_body(self.file, holder, name));
        }
        let declared = holder.map(|holder| super::alike::declared(self.file, holder, &site.name)).unwrap_or_default();
        declared.iter().any(|item| item.kind() == "function_item" && inside(*item, node))
    }
}
