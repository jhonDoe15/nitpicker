//! Which types the members of the checked parameters can be declared in: the ones whose names can be reached from the
//! parameter's text through the declarations of the package.
use super::facts::Facts;
use super::text::words;
use std::collections::{HashMap, HashSet};

/// The interfaces and type aliases that a parameter of a candidate can take members from; all of them when a
/// declaration of another package is on the way, whose text is not read here.
pub fn owner_types(own: &[Facts]) -> HashSet<String> {
    let mut declared: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, text) in own.iter().flat_map(|facts| &facts.declared) {
        declared.entry(name).or_default().push(text);
    }
    let mut called: HashMap<&str, Vec<&str>> = HashMap::new();
    for rename in own.iter().flat_map(|facts| &facts.renames) {
        called.entry(&rename.to).or_default().push(&rename.from);
    }
    let foreign: HashSet<&str> = own.iter().flat_map(|facts| &facts.foreign).map(String::as_str).collect();
    let mut pending: Vec<&str> = own.iter().flat_map(|facts| &facts.parameters).flat_map(|text| words(text)).collect();
    let mut reached: HashSet<&str> = HashSet::new();
    while let Some(name) = pending.pop() {
        if !reached.insert(name) {
            continue;
        }
        if foreign.contains(name) {
            return own.iter().flat_map(|facts| &facts.types).cloned().collect();
        }
        pending.extend(called.get(name).into_iter().flatten().copied());
        pending.extend(declared.get(name).into_iter().flatten().flat_map(|text| words(text)));
    }
    own.iter().flat_map(|facts| &facts.types).filter(|name| reached.contains(name.as_str())).cloned().collect()
}
