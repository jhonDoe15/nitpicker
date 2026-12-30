use super::copies::{self, Copied, Surroundings, cloned};
use super::source::{Block, Source};
use super::{Written, names, silent, worth};
use crate::engine::finding::Finding;
use crate::stated::facts::{Family, Stated};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

const MINIMUM_FILES: usize = 3;
const NAMED_FILES: usize = 3;
const RULE: &str = super::RULE;

struct Place {
    file: usize,
    group: usize,
    from: usize,
    to: usize,
    line: usize,
    column: usize,
    end_line: usize,
    tokens: usize,
    meaning: Meaning,
    around: Surroundings,
}

struct Shared<'p> {
    key: u64,
    places: Vec<&'p Place>,
}

type Meaning = Option<Vec<String>>;
type Wanted = Vec<(usize, Written)>;

fn package(files: &[Stated], file: usize) -> &str {
    &files[file].package
}

fn enough(files: &[Stated], places: impl Iterator<Item = usize>) -> bool {
    let mut packages: HashMap<&str, HashSet<usize>> = HashMap::new();
    places.into_iter().any(|file| {
        let held = packages.entry(package(files, file)).or_default();
        held.insert(file);
        held.len() >= MINIMUM_FILES
    })
}

fn repeated(files: &[Stated]) -> (Vec<u64>, BTreeMap<usize, Wanted>) {
    let of = |(at, stated): (usize, &Stated)| {
        let java = stated.family == Family::Java;
        stated
            .written
            .iter()
            .map(|written| (java, written.key, at, *written))
            .collect::<Vec<_>>()
    };
    let mut all: Vec<(bool, u64, usize, Written)> = files.iter().enumerate().flat_map(of).collect();
    all.par_sort_unstable_by_key(|(java, key, file, written)| (*java, *key, *file, written.from, written.length));
    let (mut keys, mut wanted) = (Vec::new(), BTreeMap::new());
    for same in all.chunk_by(|one, other| (one.0, one.1) == (other.0, other.1)) {
        if same.len() >= MINIMUM_FILES && enough(files, same.iter().map(|(_, _, file, _)| *file)) {
            for (_, _, file, written) in same {
                wanted
                    .entry(*file)
                    .or_insert_with(Wanted::new)
                    .push((keys.len(), *written));
            }
            keys.push(same[0].1);
        }
    }
    (keys, wanted)
}

fn judged(
    path: &str,
    file: usize,
    (source, copied): (&Source, &[Copied]),
    wanted: &Wanted,
    meaning: impl FnOnce(&[Block]) -> Vec<Meaning>,
) -> Vec<Place> {
    let blocks = source.find(&wanted.iter().map(|(_, written)| *written).collect::<Vec<_>>());
    let quiet = silent::file(path, source);
    let meanings = if quiet {
        vec![None; blocks.len()]
    } else {
        meaning(&blocks)
    };
    let place = |((block, meaning), group): ((Block, Meaning), usize)| {
        let (from, to) = (source.tree.part(block.first()).from, source.tree.part(block.last()).to);
        let meaning = meaning.filter(|_| worth::sharing(source, &block));
        Place {
            file,
            group,
            from,
            to,
            line: source.line(from),
            column: meaning.as_ref().map_or(0, |_| source.column(from)),
            end_line: source.line(to - 1),
            tokens: source.tokens(&block),
            meaning,
            around: Surroundings::of(copied, file, from..to),
        }
    };
    blocks
        .into_iter()
        .zip(meanings)
        .zip(wanted.iter().map(|(group, _)| *group))
        .map(place)
        .collect()
}

fn read(project: &Path, stated: &Stated, file: usize, wanted: &Wanted) -> Vec<Place> {
    let path = project.join(&stated.file);
    if stated.family == Family::Java {
        let Some(parsed) = crate::engine::runner::parse(&path, &crate::java::Java) else {
            return Vec::new();
        };
        let source = Source::java(&parsed);
        return judged(
            &stated.file,
            file,
            (&source, &copies::java(source.text)),
            wanted,
            |blocks| names::java::meaning(&stated.file, &parsed, &source, blocks),
        );
    }
    let Some(text) = crate::engine::source::read_text(&path) else {
        return Vec::new();
    };
    crate::typescript::with_tokens(&stated.file, &text, |parsed| {
        let source = Source::script(parsed);
        let copied = copies::script(parsed);
        judged(&stated.file, file, (&source, &copied), wanted, |blocks| {
            names::script::meaning(&stated.file, parsed, &source, blocks)
        })
    })
}

fn files_of(places: &[&Place]) -> BTreeSet<usize> {
    places.iter().map(|place| place.file).collect()
}

fn free<'p>(files: &[Stated], key: u64, places: &[&'p Place], held: &dyn Fn(&Place) -> bool) -> Vec<Shared<'p>> {
    let sharing = places.iter().filter(|place| place.meaning.is_some());
    if !enough(files, sharing.map(|place| place.file)) {
        return Vec::new();
    }
    let around: Vec<&Surroundings> = places.iter().map(|place| &place.around).collect();
    let mut groups: BTreeMap<(&str, &Vec<String>), Vec<&Place>> = BTreeMap::new();
    for (place, _) in places
        .iter()
        .zip(cloned(&around))
        .filter(|(place, cloned)| !cloned && !held(place))
    {
        if let Some(meaning) = &place.meaning {
            groups
                .entry((package(files, place.file), meaning))
                .or_default()
                .push(place);
        }
    }
    let shared = groups.into_values().map(|places| Shared { key, places });
    shared
        .filter(|shared| files_of(&shared.places).len() >= MINIMUM_FILES)
        .collect()
}

fn others(files: &[Stated], within: &BTreeSet<usize>, own: usize) -> String {
    let named: Vec<String> = within
        .iter()
        .filter(|file| **file != own)
        .map(|file| format!("`{}`", files[*file].file))
        .collect();
    let more = named.len().saturating_sub(NAMED_FILES);
    if more > 0 {
        let plural = if more == 1 { "file" } else { "files" };
        return format!("{} and {more} more {plural}", named[..NAMED_FILES].join(", "));
    }
    let (last, rest) = named.split_last().expect("another file");
    if rest.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", rest.join(", "))
    }
}

fn told(files: &[Stated], place: &Place, within: &BTreeSet<usize>) -> String {
    let lines = place.end_line - place.line + 1;
    let (subject, object) = match lines {
        1 => ("This line is".to_string(), "it"),
        _ => (format!("These {lines} lines are"), "them"),
    };
    let others = others(files, within, place.file);
    format!("{subject} also written in {others}. Move {object} into one function and call it from each.")
}

pub fn findings(project: &Path, files: &[Stated], held: &HashMap<&str, Vec<(usize, usize)>>) -> Vec<Finding> {
    let (keys, wanted) = repeated(files);
    let wanted: Vec<(usize, Wanted)> = wanted.into_iter().collect();
    let places: Vec<Place> = wanted
        .par_iter()
        .flat_map_iter(|(file, wanted)| read(project, &files[*file], *file, wanted))
        .collect();
    let mut groups: Vec<Vec<&Place>> = vec![Vec::new(); keys.len()];
    for place in &places {
        groups[place.group].push(place);
    }
    let kept = |place: &Place| {
        let mut spans = held.get(files[place.file].file.as_str()).into_iter().flatten();
        spans.any(|(from, to)| *from <= place.line && place.end_line <= *to)
    };
    let mut shared: Vec<Shared> = keys
        .iter()
        .zip(&groups)
        .flat_map(|(key, places)| free(files, *key, places, &kept))
        .collect();
    shared.sort_by_key(|shared| {
        let first = shared.places[0];
        (std::cmp::Reverse(first.tokens), first.file, first.from)
    });
    untaken(shared)
        .iter()
        .flat_map(|shared| reported(files, shared))
        .collect()
}

/// Leaves out the places inside a block an earlier group reports, and the groups with too few files left.
fn untaken(shared: Vec<Shared>) -> Vec<Shared> {
    let mut taken: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    let mut left = Vec::new();
    for Shared { key, mut places } in shared {
        places.retain(|place| {
            let mut spans = taken.get(&place.file).into_iter().flatten();
            !spans.any(|(from, to)| *from < place.to && place.from < *to)
        });
        if files_of(&places).len() < MINIMUM_FILES {
            continue;
        }
        for place in &places {
            taken.entry(place.file).or_default().push((place.from, place.to));
        }
        left.push(Shared { key, places });
    }
    left
}

/// One finding for the first place of each file in a row.
fn reported(files: &[Stated], shared: &Shared) -> Vec<Finding> {
    let within = files_of(&shared.places);
    let mut last = None;
    let mut found = Vec::new();
    for place in &shared.places {
        if last.replace(place.file) != Some(place.file) {
            let at = (place.line, place.column);
            let subject = format!("{:016x}", shared.key);
            let told = told(files, place, &within);
            found.push(crate::stated::finding(&files[place.file].file, at, RULE, subject, told));
        }
    }
    found
}
