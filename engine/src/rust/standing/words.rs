use super::declared;
use crate::engine::source::{SourceFile, ancestor, children, named_children, parent};
use crate::rust::crates::{Model, Site, bindings};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;
use tree_sitter::Node;

const PATHS: &[&str] = &[
    "identifier",
    "type_identifier",
    "scoped_identifier",
    "scoped_type_identifier",
];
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

type Places = HashMap<(usize, String), Meaning>;
type Bindings<'f> = HashMap<usize, Rc<Vec<(Range<usize>, &'f str)>>>;

pub struct Reader<'f> {
    pub file: &'f SourceFile,
    pub model: Model<'f>,
    pub(in crate::rust) sites: RefCell<Sites>,
    places: RefCell<Places>,
    bindings: RefCell<Bindings<'f>>,
}

type Bound<'b, 'f> = &'b dyn Fn(Node<'f>, &str) -> bool;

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

pub fn spelling<'f>(file: &'f SourceFile, node: Node, parts: &mut Vec<&'f str>) {
    if DROPPED.contains(&node.kind()) {
        return;
    }
    let kids = children(node);
    if WHOLE.contains(&node.kind()) || kids.is_empty() {
        parts.extend(file.text_of(node).split_whitespace());
    } else {
        for kid in kids {
            spelling(file, kid, parts);
        }
    }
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

impl<'f> Reader<'f> {
    pub fn of(file: &'f SourceFile) -> Reader<'f> {
        Reader {
            file,
            model: Model::laid_out(file),
            sites: RefCell::default(),
            places: RefCell::default(),
            bindings: RefCell::default(),
        }
    }

    pub fn placed(&self, node: Node) -> Option<Node<'f>> {
        let mut at = self
            .file
            .tree
            .root_node()
            .descendant_for_byte_range(node.start_byte(), node.end_byte())?;
        while at.kind_id() != node.kind_id() {
            at = parent(at).filter(|outer| outer.byte_range() == node.byte_range())?;
        }
        Some(at)
    }

    pub fn words(&self, node: Node<'f>, bound: Bound<'_, 'f>) -> Vec<Word> {
        let mut words = Vec::new();
        self.read(node, bound, &mut words);
        words
    }

    pub fn binds(&self, node: Node<'f>, name: &str) -> bool {
        let Some(function) = ancestor(node, &["function_item"]) else {
            return false;
        };
        let mut known = self.bindings.borrow_mut();
        let bound = known
            .entry(function.start_byte())
            .or_insert_with(|| Rc::new(bindings(self.file, function)));
        bound
            .iter()
            .any(|(scope, bound)| *bound == name && scope.contains(&node.start_byte()))
    }

    fn raw(&self, node: Node, words: &mut Vec<Word>) {
        let parts = self.file.text_of(node).split_whitespace();
        words.extend(parts.map(|part| Word {
            spelled: part.to_string(),
            meaning: Meaning::Raw,
        }));
    }

    fn read(&self, node: Node<'f>, bound: Bound<'_, 'f>, words: &mut Vec<Word>) {
        let kind = node.kind();
        if DROPPED.contains(&kind) {
            return;
        }
        let kids = children(node);
        if let Some(method) = self.called(node) {
            words.push(method);
        } else if WHOLE.contains(&kind) {
            self.raw(node, words);
        } else if PATHS.contains(&kind) && crate::rust::crates::segments(self.file.text_of(node)).is_some() {
            self.path(node, bound, words);
        } else if kids.is_empty() {
            self.raw(node, words);
        } else {
            let name = node.child_by_field_name("name").filter(|_| kind.starts_with("scoped_"));
            for kid in kids {
                if Some(kid) == name {
                    self.raw(kid, words);
                } else {
                    self.read(kid, bound, words);
                }
            }
        }
    }

    fn path(&self, node: Node<'f>, bound: Bound<'_, 'f>, words: &mut Vec<Word>) {
        let written = self.file.text_of(node);
        if let Some(chosen) = written
            .strip_prefix(OF_ITSELF)
            .and_then(|name| self.associated(node, name))
        {
            return self.read(chosen, bound, words);
        }
        if node.kind() == "identifier" && bound(node, written) {
            return self.raw(node, words);
        }
        let mut arguments = Vec::new();
        type_arguments(node, &mut arguments);
        let spelled = crate::rust::crates::segments(written).unwrap_or_default().join("::");
        words.push(Word {
            spelled,
            meaning: self.meaning(node, written),
        });
        for list in arguments {
            self.read(list, bound, words);
        }
    }

    fn meaning(&self, node: Node<'f>, written: &str) -> Meaning {
        if let Some(name) = written.strip_prefix(OF_ITSELF) {
            return self.member(node, name).unwrap_or(Meaning::Unplaced);
        }
        let Some(scope) = self.model.scope_around(node, written) else {
            return Meaning::Unplaced;
        };
        let known = self
            .places
            .borrow()
            .get(&(scope.start_byte(), written.to_string()))
            .cloned();
        let meaning = known.unwrap_or_else(|| {
            let found = self.stands_for(scope, written);
            self.places
                .borrow_mut()
                .insert((scope.start_byte(), written.to_string()), found.clone());
            found
        });
        let recursive = match &meaning {
            Meaning::Item { id, .. } => self.is_around(node, self.sites.borrow().get(id)),
            _ => false,
        };
        if recursive { Meaning::Unplaced } else { meaning }
    }

    fn stands_for(&self, scope: Node<'f>, written: &str) -> Meaning {
        self.model.standing(scope, written).map_or(Meaning::Unplaced, |found| {
            let rest = found.rest.iter().map(|part| format!("::{part}")).collect();
            if let Some(site) = found.site {
                self.sites.borrow_mut().insert(found.id.clone(), site);
            }
            Meaning::Item { id: found.id, rest }
        })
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
        let named = |item: &Node| {
            item.child_by_field_name("name")
                .is_some_and(|found| self.file.text_of(found) == name)
        };
        items
            .into_iter()
            .find(|item| item.kind() == "type_item" && named(item))?
            .child_by_field_name("type")
    }

    pub(in crate::rust) fn is_around(&self, node: Node<'f>, site: Option<&Site>) -> bool {
        let Some(function) = site.and_then(|site| self.enclosing(node, &site.name)) else {
            return false;
        };
        let modules = self.model.modules_around(function);
        let method =
            ancestor(function, &["impl_item", "trait_item", "mod_item"]).filter(|block| block.kind() == "impl_item");
        let owner = method.and_then(|block| declared::implemented(self.file, block));
        let here = crate::rust::crates::normal(self.file.path.as_ref());
        site.is_some_and(|site| {
            let within = modules.is_some_and(|(_, within)| within == site.within);
            within && site.owner.as_deref() == owner && site.file == here
        })
    }

    fn enclosing(&self, node: Node<'f>, name: &str) -> Option<Node<'f>> {
        let mut function = ancestor(node, &["function_item"]);
        while let Some(found) = function {
            let named = found
                .child_by_field_name("name")
                .map(|found| crate::rust::crates::plain(self.file.text_of(found)));
            if named.as_deref() == Some(name) {
                return Some(found);
            }
            function = ancestor(found, &["function_item"]);
        }
        None
    }
}
