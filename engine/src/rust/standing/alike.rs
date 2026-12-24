use super::words::{Meaning, Reader, Sites, Word};
use crate::engine::source::{SourceFile, named_children};
use crate::rust::crates::{Site, bound_locally};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use tree_sitter::Node;

const FUNCTIONS: &[&str] = &["function_item", "function_signature_item"];
const ITEMS: &[&str] =
    &["struct_item", "enum_item", "union_item", "trait_item", "type_item", "const_item", "static_item"];
const SHARED_STATE: &str = "static_item";

struct Definition {
    spelled: String,
    words: Vec<Word>,
    shared_state: bool,
}

pub fn module_body<'t>(file: &SourceFile, holder: Node<'t>, name: &str) -> Option<Node<'t>> {
    let mut modules = named_children(holder).into_iter().filter(|item| item.kind() == "mod_item");
    modules.find(|item| named(file, *item, name))?.child_by_field_name("body")
}

fn named(file: &SourceFile, item: Node, name: &str) -> bool {
    item.child_by_field_name("name").is_some_and(|found| crate::rust::crates::plain(file.text_of(found)) == name)
}

fn implements(file: &SourceFile, item: Node, name: &str) -> bool {
    let Some(mut kind) = item.child_by_field_name("type").filter(|_| item.kind() == "impl_item") else {
        return false;
    };
    if kind.kind() == "generic_type" {
        kind = kind.child_by_field_name("type").unwrap_or(kind);
    }
    file.text_of(kind) == name
}

pub fn declared<'t>(file: &SourceFile, holder: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let item = |node: &Node| {
        let declares = ITEMS.contains(&node.kind()) || FUNCTIONS.contains(&node.kind());
        declares && named(file, *node, name) || implements(file, *node, name)
    };
    named_children(holder).into_iter().filter(item).collect()
}

fn definition<'f>(reader: &Reader<'f>, site: &Site) -> Option<Definition> {
    let file = reader.file;
    let mut holder = file.tree.root_node();
    for name in &site.within {
        holder = module_body(file, holder, name)?;
    }
    let items = declared(file, holder, &site.name);
    if items.is_empty() {
        return None;
    }
    let bound = |node: Node, name: &str| bound_locally(file, node, name);
    let mut words = Vec::new();
    for item in &items {
        for attribute in crate::rust::attributes(file, *item).into_iter().filter(|text| !text.starts_with("#[doc")) {
            words.push(Word { spelled: attribute.to_string(), meaning: Meaning::Raw });
        }
        words.extend(reader.words(*item, &bound));
    }
    let spelled = words.iter().map(|word| word.spelled.as_str()).collect::<Vec<_>>().join(" ");
    Some(Definition { spelled, words, shared_state: items.iter().any(|item| item.kind() == SHARED_STATE) })
}

fn read_file(file: &PathBuf, sites: &[(String, Site)]) -> (Vec<(String, Option<Definition>)>, Sites) {
    let Some(source) = crate::engine::runner::parse(file, &crate::rust::Rust)
        .filter(|source| crate::engine::guard::within_limit(&source.tree))
    else {
        return (sites.iter().map(|(id, _)| (id.clone(), None)).collect(), Sites::new());
    };
    let reader = Reader::of(&source);
    let found = sites.iter().map(|(id, site)| (id.clone(), definition(&reader, site))).collect();
    (found, reader.sites.take())
}

#[derive(Default)]
struct Definitions {
    sites: Sites,
    known: HashMap<String, Option<Definition>>,
    unlike: HashSet<(String, String)>,
}

impl Definitions {
    fn load(&mut self, ids: &[&String]) {
        let mut files: BTreeMap<PathBuf, Vec<(String, Site)>> = BTreeMap::new();
        for id in ids.iter().filter(|id| !self.known.contains_key(**id)) {
            if let Some(site) = self.sites.get(*id) {
                files.entry(site.file.clone()).or_default().push(((*id).clone(), site.clone()));
            }
        }
        let read: Vec<_> = files.par_iter().map(|(file, sites)| read_file(file, sites)).collect();
        for (found, sites) in read {
            self.known.extend(found);
            self.sites.extend(sites);
        }
    }

    fn alike(&mut self, left: &str, right: &str, assumed: &mut HashSet<(String, String)>) -> bool {
        let pair = (left.to_string(), right.to_string());
        if left == right || assumed.contains(&pair) {
            return true;
        }
        if self.unlike.contains(&pair) {
            return false;
        }
        assumed.insert(pair.clone());
        let same = self.inner(left, right).is_some_and(|inner| {
            inner.into_iter().all(|(one, other)| self.alike(&one, &other, assumed))
        });
        if !same {
            self.unlike.insert(pair);
        }
        same
    }

    fn inner(&mut self, left: &str, right: &str) -> Option<Vec<(String, String)>> {
        self.load(&[&left.to_string(), &right.to_string()]);
        let one = self.known.get(left)?.as_ref()?;
        let other = self.known.get(right)?.as_ref()?;
        if one.shared_state || other.shared_state || one.spelled != other.spelled {
            return None;
        }
        let mut pairs = Vec::new();
        for (one, other) in one.words.iter().zip(&other.words) {
            match (&one.meaning, &other.meaning) {
                (Meaning::Item { id, rest }, Meaning::Item { id: other, rest: others }) if rest == others => {
                    pairs.push((id.clone(), other.clone()));
                }
                (Meaning::Item { .. }, Meaning::Item { .. }) => return None,
                _ => {}
            }
        }
        Some(pairs)
    }
}

pub fn representatives(sites: Sites) -> HashMap<String, String> {
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, site) in &sites {
        names.entry(site.name.clone()).or_default().push(id.clone());
    }
    names.retain(|_, ids| ids.len() > 1);
    let mut definitions = Definitions { sites, ..Definitions::default() };
    definitions.load(&names.values().flatten().collect::<Vec<_>>());
    let mut found = HashMap::new();
    for ids in names.into_values() {
        let mut groups: HashMap<String, Vec<String>> = HashMap::new();
        for id in ids {
            let Some(Some(definition)) = definitions.known.get(&id) else { continue };
            let group = groups.entry(definition.spelled.clone()).or_default();
            match group.iter().find(|first| definitions.alike(first, &id, &mut HashSet::new())) {
                Some(first) => {
                    found.insert(id, first.clone());
                }
                None => group.push(id),
            }
        }
    }
    found
}
