use super::declared;
use super::words::{Meaning, Reader, Sites, Word, spelling};
use crate::engine::source::{ParentTable, SourceFile};
use crate::rust::crates::Site;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

const SHARED_STATE: &str = "static_item";

type Pair = (String, String);
type Placed = (String, Site);

fn nodes<'f>(reader: &Reader<'f>, site: &Site) -> Vec<Node<'f>> {
    let file = reader.file;
    let root = Some(file.tree.root_node());
    let holder = site
        .within
        .iter()
        .fold(root, |holder, name| declared::module_body(file, holder?, name));
    holder
        .map(|holder| declared::items(file, holder, site))
        .unwrap_or_default()
}

fn attributes<'f>(reader: &Reader<'f>, item: Node<'f>) -> Vec<&'f str> {
    let written = crate::rust::attributes(reader.file, item);
    written.into_iter().filter(|text| !text.starts_with("#[doc")).collect()
}

fn text(reader: &Reader, site: &Site) -> Option<String> {
    let items = nodes(reader, site);
    if items.is_empty() || items.iter().any(|item| item.kind() == SHARED_STATE) {
        return None;
    }
    let mut parts = Vec::new();
    for item in items {
        parts.extend(attributes(reader, item));
        spelling(reader.file, item, &mut parts);
    }
    Some(parts.join(" "))
}

fn words(reader: &Reader, site: &Site) -> Vec<Word> {
    let bound = |node, name: &str| reader.binds(node, name);
    nodes(reader, site)
        .into_iter()
        .flat_map(|item| reader.words(item, &bound))
        .collect()
}

fn read_file<T>(file: &Path, sites: &[Placed], read: impl Fn(&Reader, &Site) -> T) -> (Vec<(String, T)>, Sites) {
    let placed = |source: &SourceFile| {
        if !crate::engine::guard::within_limit(&source.tree) {
            return Default::default();
        }
        let _parents = ParentTable::of(source.tree.root_node());
        let reader = Reader::of(source);
        let found = sites
            .iter()
            .map(|(id, site)| (id.clone(), read(&reader, site)))
            .collect();
        (found, reader.sites.take())
    };
    crate::rust::context::parsed(file, placed).unwrap_or_default()
}

#[derive(Default)]
struct Definitions {
    sites: Sites,
    texts: HashMap<String, Option<String>>,
    words: HashMap<String, Vec<Word>>,
    unlike: HashSet<Pair>,
}

impl Definitions {
    fn by_file(&self, ids: impl Iterator<Item = String>) -> BTreeMap<PathBuf, Vec<Placed>> {
        let mut files: BTreeMap<PathBuf, Vec<Placed>> = BTreeMap::new();
        for id in ids.collect::<HashSet<_>>() {
            if let Some(site) = self.sites.get(&id) {
                files.entry(site.file.clone()).or_default().push((id, site.clone()));
            }
        }
        files
    }

    fn load_texts(&mut self, pairs: &[Pair]) {
        let wanted = pairs.iter().flat_map(|(one, other)| [one, other]);
        let files = self.by_file(wanted.filter(|id| !self.texts.contains_key(*id)).cloned());
        let read: Vec<_> = files
            .par_iter()
            .map(|(file, sites)| read_file(file, sites, text))
            .collect();
        self.texts.extend(read.into_iter().flat_map(|(found, _)| found));
        for id in files.into_values().flatten().map(|(id, _)| id) {
            self.texts.entry(id).or_default();
        }
    }

    fn load_words(&mut self, pairs: &[Pair]) {
        let wanted = pairs.iter().flat_map(|(one, other)| [one, other]);
        let files = self.by_file(wanted.filter(|id| !self.words.contains_key(*id)).cloned());
        let read: Vec<_> = files
            .par_iter()
            .map(|(file, sites)| read_file(file, sites, words))
            .collect();
        for (found, sites) in read {
            self.words.extend(found);
            self.sites.extend(sites);
        }
    }

    fn same_text(&self, (one, other): &Pair) -> bool {
        let text = |id: &str| self.texts.get(id).and_then(Option::as_ref);
        text(one).is_some_and(|found| Some(found) == text(other))
    }

    fn load(&mut self, mut pairs: Vec<Pair>) {
        let mut seen: HashSet<Pair> = pairs.iter().cloned().collect();
        while !pairs.is_empty() {
            self.load_texts(&pairs);
            pairs.retain(|pair| self.same_text(pair));
            self.load_words(&pairs);
            let inner = pairs.iter().filter_map(|pair| self.inner(pair)).flatten();
            pairs = inner
                .filter(|(one, other)| one != other)
                .filter(|pair| seen.insert(pair.clone()))
                .collect();
        }
    }

    fn inner(&self, (one, other): &Pair) -> Option<Vec<Pair>> {
        let (one, other) = (self.words.get(one)?, self.words.get(other)?);
        let mut pairs = Vec::new();
        for (one, other) in one.iter().zip(other) {
            if let (
                Meaning::Item { id, rest },
                Meaning::Item {
                    id: found,
                    rest: others,
                },
            ) = (&one.meaning, &other.meaning)
            {
                if rest != others {
                    return None;
                }
                pairs.push((id.clone(), found.clone()));
            }
        }
        (one.len() == other.len()).then_some(pairs)
    }

    fn alike(&mut self, pair: Pair, assumed: &mut HashSet<Pair>) -> bool {
        if pair.0 == pair.1 || assumed.contains(&pair) {
            return true;
        }
        if self.unlike.contains(&pair) {
            return false;
        }
        assumed.insert(pair.clone());
        if !(self.words.contains_key(&pair.0) && self.words.contains_key(&pair.1)) {
            self.load(vec![pair.clone()]);
        }
        let inner = Some(&pair)
            .filter(|pair| self.same_text(pair))
            .and_then(|pair| self.inner(pair));
        let same = inner.is_some_and(|inner| inner.into_iter().all(|pair| self.alike(pair, assumed)));
        if !same {
            self.unlike.insert(pair);
        }
        same
    }
}

fn first_with_each(ids: &[String]) -> Vec<Pair> {
    ids.iter().skip(1).map(|id| (ids[0].clone(), id.clone())).collect()
}

fn groups(ids: Vec<String>, key: impl Fn(&str) -> Option<String>) -> Vec<Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in ids {
        if let Some(key) = key(&id) {
            found.entry(key).or_default().push(id);
        }
    }
    found.into_values().filter(|ids| ids.len() > 1).collect()
}

pub fn representatives(sites: Sites) -> HashMap<String, String> {
    let named = groups(sites.keys().cloned().collect(), |id| {
        sites.get(id).map(|site| site.name.clone())
    });
    let mut definitions = Definitions {
        sites,
        ..Definitions::default()
    };
    definitions.load_texts(&named.iter().flat_map(|ids| first_with_each(ids)).collect::<Vec<_>>());
    let text = |id: &str| definitions.texts.get(id).cloned().flatten();
    let alike: Vec<Vec<String>> = named.into_iter().flat_map(|ids| groups(ids, text)).collect();
    definitions.load(alike.iter().flat_map(|ids| first_with_each(ids)).collect());
    let mut found = HashMap::new();
    for ids in alike {
        let mut firsts: Vec<String> = Vec::new();
        for id in ids {
            let same = |first: &&String| definitions.alike(((*first).clone(), id.clone()), &mut HashSet::new());
            match firsts.iter().find(same) {
                Some(first) => {
                    found.insert(id, first.clone());
                }
                None => firsts.push(id),
            }
        }
    }
    found
}
