use super::{Call, Found, List, Search, owner};
use crate::engine::finding::Finding;
use crate::rust::rules::loops::keyed_scan::changes::Change;
use crate::rust::rules::loops::keyed_scan::few::few;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::declared_twice;
use std::collections::{BTreeMap, HashMap, HashSet};

struct Changes<'f> {
    index: methods::Index<'f>,
    changing: HashMap<&'f str, &'f [Change]>,
}

impl Changes<'_> {
    fn fits(&self, search: &Search, call: &Call) -> bool {
        let list = match &search.list {
            List::Own(field) => Some((field, Some(owner(&search.function)))).filter(|_| call.on_kept),
            List::Given(at) => call.kept.iter().find(|kept| kept.at == *at).map(|kept| {
                let on = Some(call.owner.as_str()).filter(|_| kept.own);
                (&kept.name, on)
            }),
        };
        let Some((list, on)) = list.filter(|_| search.keys.iter().any(|key| call.varying.contains(key))) else {
            return false;
        };
        let matters = |change: &Change| {
            let read = change.field.as_ref().zip(search.tested.as_ref());
            let harmless = change.only_grows && matches!(search.list, List::Own(_));
            !harmless && change.list == *list && read.is_none_or(|(field, tested)| tested.contains(field))
        };
        let other = |name: &String| {
            self.index
                .resolve(name)
                .filter(|other| *other != search.function && Some(owner(other)) == on)
        };
        !call.changed.iter().any(matters)
            && !call.beside.iter().filter_map(other).any(|other| {
                self.changing
                    .get(other.as_str())
                    .is_some_and(|changes| changes.iter().any(matters))
            })
    }
}

fn message(search: &Search, call: &Call, from: &str) -> String {
    let name = from.rsplit(['/', '\\']).next().unwrap_or_default();
    let build = match &search.list {
        List::Own(_) => "keep a `HashMap` by that key beside the list and look it up",
        List::Given(_) => "build a `HashMap` from that key once before the loop and look it up",
    };
    format!(
        "`{}` is scanned by a key on every call, and `{}` calls it for every element of `{}` ({name}:{}): {build}.",
        search.name, call.text, call.walked, call.line
    )
}

pub fn finish(files: &BTreeMap<String, Found>, id: &str, out: &mut Vec<Finding>) {
    let index = methods::Index::of(files.values().map(|file| &file.facts));
    let twice = declared_twice(files.values().flat_map(|file| &file.declared));
    let mut calls: HashMap<String, Vec<(&str, &Call)>> = HashMap::new();
    for (path, file) in files {
        for call in &file.calls {
            if let Some(target) = index.resolve(&call.target).filter(|target| !twice.contains(target)) {
                calls.entry(target).or_default().push((path, call));
            }
        }
    }
    let changing = files.values().flat_map(|file| &file.changing);
    let changes = Changes {
        index,
        changing: changing
            .map(|(name, changes)| (name.as_str(), changes.as_slice()))
            .collect(),
    };
    let mut seen = HashSet::new();
    for (path, file) in files {
        for search in file.searches.iter().filter(|search| !few(&changes.index, search)) {
            let called = calls
                .get(&search.function)
                .into_iter()
                .flatten()
                .find(|(_, call)| changes.fits(search, call));
            let Some((from, call)) = called.filter(|_| seen.insert((path, search.line, search.column))) else {
                continue;
            };
            out.push(Finding {
                file: path.clone(),
                line: search.line,
                column: search.column,
                rule: id.to_string(),
                message: message(search, call, from),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
}
