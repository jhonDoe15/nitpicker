//! How many iterations over each flagged type the project's sources guard, which of them read deleted items on
//! purpose, and the helpers that return the narrowed type.
use super::flags::flag_of;
use super::including::{CallSites, names_of_owners, receives_including_deleted, record_call};
use super::iterations::{Iteration, iterations_in};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{callee_name, descendants_of};
use crate::typescript::rules::program_index::{each_file, percent, project_sources};
use crate::typescript::rules::queries::js_patterns::js_pattern;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

const MIN_ITERATIONS: usize = 5;
const MIN_SHARE: f64 = 0.8;

pub static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        r"(?:^|/)(?:test|tests|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__)/|\.(?:test|spec)\.[^/]+$",
        false,
    )
});

struct Entry {
    name: &'static str,
    alias: Option<String>,
    total: usize,
    guarded: usize,
}

pub struct Followed {
    pub name: &'static str,
    pub alias: Option<String>,
    pub helper: Option<String>,
    pub share: u32,
}

/// The iterations of each project source file, for the session that found them: the linted file's are not asked about
/// again.
pub type ByFile = HashMap<String, Vec<Iteration>>;

/// What the iterations of the whole project come to. It names nodes by file and place and holds no type, so one
/// session makes it for all of them.
pub struct Index {
    files: Vec<String>,
    entries: Vec<(String, Entry)>,
    /// The places in each file of the iterations that read deleted items on purpose.
    intended: HashMap<String, HashSet<u32>>,
}

/// Helper names by flag key with their call counts, in the order first seen.
struct Helpers(Vec<(String, Vec<(String, usize)>)>);

fn call_sites(types: &mut Types, files: &[String], iterations: &[&Iteration]) -> CallSites {
    let slots: Vec<_> = iterations.iter().filter_map(|each| each.slot.clone()).collect();
    let names = names_of_owners(&slots);
    let mut sites = CallSites::new();
    if names.is_empty() {
        return sites;
    }
    each_file(types, files, |types, root| {
        for node in &descendants_of(&root, &[k::CALL_EXPRESSION]) {
            record_call(types, &names, &mut sites, node);
        }
    });
    sites
}

/// `buildIndex`.
pub fn build(types: &mut Types, by_file: &mut ByFile) -> Index {
    let files = project_sources(types, &TEST_PATH);
    each_file(types, &files, |types, root| {
        let found = iterations_in(types, &root);
        by_file.insert(root.path.to_string(), found);
    });
    let all: Vec<&Iteration> = files.iter().filter_map(|file| by_file.get(file)).flatten().collect();
    let sites = call_sites(types, &files, &all);
    let mut intended: HashMap<String, HashSet<u32>> = HashMap::new();
    let mut entries: Vec<(String, Entry)> = Vec::new();
    for each in &all {
        let passed = each
            .slot
            .as_ref()
            .is_some_and(|slot| receives_including_deleted(slot, &sites));
        if each.includes_deleted || passed {
            let places = intended.entry(each.node.path.to_string()).or_default();
            places.insert(each.node.index);
            continue;
        }
        let at = entries
            .iter()
            .position(|(key, _)| *key == each.flag.key)
            .unwrap_or_else(|| {
                entries.push((
                    each.flag.key.clone(),
                    Entry {
                        name: each.flag.name,
                        alias: None,
                        total: 0,
                        guarded: 0,
                    },
                ));
                entries.len() - 1
            });
        let entry = &mut entries[at].1;
        entry.total += 1;
        entry.guarded += usize::from(each.guarded);
        if entry.alias.is_none() && each.flag.narrowed {
            entry.alias.clone_from(&each.flag.alias);
        }
    }
    Index {
        files,
        entries,
        intended,
    }
}

/// `narrowedHelper`: a call returning an array of the narrowed element type, by the callee's name.
fn narrowed_helper(types: &mut Types, call: &At) -> Option<(String, String)> {
    let kind: Type = types.type_at_handle(&call.handle())?;
    if !(types.is_array_type(&kind) && Types::is_reference(&kind)) {
        return None;
    }
    let element = types.type_arguments(&kind).into_iter().next()?;
    let flag = flag_of(types, &element, call)?;
    let name = callee_name(call)?;
    flag.narrowed.then_some((flag.key, name))
}

impl Index {
    pub fn is_intended(&self, node: &At) -> bool {
        self.intended
            .get(&*node.path)
            .is_some_and(|places| places.contains(&node.index))
    }

    fn helpers(&self, types: &mut Types) -> Arc<Helpers> {
        types.common(0, |types| {
            let mut counts: Vec<(String, Vec<(String, usize)>)> = Vec::new();
            let keys: HashSet<String> = self.entries.iter().map(|(key, _)| key.clone()).collect();
            each_file(types, &self.files, |types, root| {
                for node in &descendants_of(&root, &[k::CALL_EXPRESSION]) {
                    let Some((key, name)) = narrowed_helper(types, node).filter(|(key, _)| keys.contains(key)) else {
                        continue;
                    };
                    let at = counts.iter().position(|(known, _)| *known == key).unwrap_or_else(|| {
                        counts.push((key.clone(), Vec::new()));
                        counts.len() - 1
                    });
                    match counts[at].1.iter_mut().find(|(known, _)| *known == name) {
                        Some(helper) => helper.1 += 1,
                        None => counts[at].1.push((name, 1)),
                    }
                }
            });
            Helpers(counts)
        })
    }

    /// `followedFlag`: the flag at least four in five of the project's iterations over the type skip, with the
    /// helper most often used to get the narrowed type.
    pub fn followed(&self, types: &mut Types, key: &str) -> Option<Followed> {
        let (_, entry) = self.entries.iter().find(|(known, _)| known == key)?;
        if entry.total < MIN_ITERATIONS || (entry.guarded as f64 / entry.total as f64) < MIN_SHARE {
            return None;
        }
        let (name, alias, share) = (entry.name, entry.alias.clone(), percent(entry.guarded, entry.total));
        let helpers = self.helpers(types);
        let mut best: Option<&(String, usize)> = None;
        for each in helpers
            .0
            .iter()
            .find(|(known, _)| known == key)
            .map_or_default(|(_, named)| named.as_slice())
        {
            if best.is_none_or(|top| each.1 > top.1) {
                best = Some(each);
            }
        }
        Some(Followed {
            name,
            alias,
            helper: best.map(|(name, _)| name.clone()),
            share,
        })
    }
}
