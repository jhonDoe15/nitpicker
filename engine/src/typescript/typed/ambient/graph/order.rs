//! The order of the files in a program. The compiler lists a file after those it loads, and a union is written, and
//! the first of several declarations is taken, in that order. So the files that are left must keep it.
use crate::typescript::typed::ambient::packages::types_folder;
use oxc_resolver::{ResolveOptions, Resolver};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

const ENDINGS: [&str; 11] = [
    ".d.ts", ".d.mts", ".d.cts", ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs",
];

fn stem(file: &str) -> &str {
    ENDINGS
        .iter()
        .find_map(|ending| file.strip_suffix(ending))
        .unwrap_or(file)
}

pub struct Order {
    places: HashMap<String, usize>,
    /// The turn of each file when the files are named as roots.
    turns: Vec<usize>,
    /// The files that each file loads.
    loaded: Vec<Vec<usize>>,
}

/// The declarations that stand for a script.
fn declarations(script: &str) -> Option<String> {
    let (stem, ending) = script.rsplit_once('.')?;
    ending
        .contains("js")
        .then(|| format!("{stem}.d.{}", ending.replace("js", "ts").replace('x', "")))
}

/// Finds a module nearly as the compiler does. A miss is found out later, by the order of the program it leads to.
fn resolver() -> Resolver {
    let texts = |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
    let alias = |script: &str, sources: &[&str]| (script.to_string(), texts(sources));
    Resolver::new(ResolveOptions {
        extensions: texts(&[".ts", ".tsx", ".d.ts", ".js", ".jsx"]),
        extension_alias: vec![
            alias(".js", &[".ts", ".tsx", ".d.ts", ".js"]),
            alias(".jsx", &[".tsx", ".d.ts", ".jsx"]),
            alias(".mjs", &[".mts", ".d.mts", ".mjs"]),
            alias(".cjs", &[".cts", ".d.cts", ".cjs"]),
        ],
        main_fields: texts(&["types", "typings", "main"]),
        condition_names: texts(&["types", "import", "require", "node", "default"]),
        ..ResolveOptions::default()
    })
}

/// The files of the graph that each one loads.
fn loaded(files: &[String], loads: &[&[String]]) -> Vec<Vec<usize>> {
    let names: HashMap<&str, usize> = files.iter().enumerate().map(|(at, file)| (file.as_str(), at)).collect();
    let stems: HashMap<&str, usize> = files.iter().enumerate().map(|(at, file)| (stem(file), at)).collect();
    let resolver = resolver();
    let named = |file: &str, name: &String| {
        let folder = Path::new(file).parent().unwrap_or(Path::new(""));
        let types = format!("@types/{}", types_folder(name));
        [name, &types].into_iter().find_map(|name| {
            let found = resolver
                .resolve(folder, name)
                .ok()?
                .path()
                .to_string_lossy()
                .replace('\\', "/");
            let declared = declarations(&found).and_then(|file| names.get(file.as_str()));
            declared
                .or(names.get(found.as_str()))
                .or_else(|| stems.get(stem(&found)))
                .copied()
        })
    };
    files
        .par_iter()
        .zip(loads)
        .map(|(file, loads)| loads.iter().filter_map(|name| named(file, name)).collect())
        .collect()
}

/// The order in which the compiler came upon the files. A file that loads one listed after itself was reached from
/// that one, so the later file was found before the earlier and before everything listed between them.
fn found_order(loaded: &[Vec<usize>]) -> Vec<usize> {
    let mut first: Vec<usize> = (0..loaded.len()).collect();
    for (at, named) in loaded.iter().enumerate() {
        for later in named.iter().filter(|later| **later > at) {
            first[*later] = first[*later].min(at);
        }
    }
    for at in 0..first.len() {
        let mut before = at;
        while before > first[at] {
            before -= 1;
            first[at] = first[at].min(first[before]);
        }
    }
    let mut found: Vec<usize> = (0..first.len()).collect();
    found.sort_by_key(|at| (first[*at], Reverse(*at)));
    found
}

impl Order {
    pub fn of(files: &[String], loads: &[&[String]]) -> Order {
        let loaded = loaded(files, loads);
        let mut turns = vec![0; files.len()];
        for (turn, at) in found_order(&loaded).into_iter().enumerate() {
            turns[at] = turn;
        }
        Order {
            places: files.iter().cloned().zip(0..).collect(),
            turns,
            loaded,
        }
    }

    pub fn turn(&self, at: usize) -> usize {
        self.turns[at]
    }

    pub fn place(&self, file: &str) -> Option<usize> {
        self.places.get(file).copied()
    }

    /// Adds every file that these load, and those load in turn.
    pub fn follow(&self, found: &mut BTreeSet<usize>) {
        let mut pending: Vec<usize> = found.iter().copied().collect();
        while let Some(at) = pending.pop() {
            pending.extend(self.loaded[at].iter().copied().filter(|next| found.insert(*next)));
        }
    }

    /// Whether a program lists its files of the graph first, and in the order of the graph.
    pub fn is_kept<'f>(&self, program: impl Iterator<Item = &'f String>) -> bool {
        let mut last = Some(0);
        for file in program {
            last = match (last, self.place(file)) {
                (Some(last), Some(at)) if at >= last => Some(at),
                (_, None) => None,
                _ => return false,
            };
        }
        true
    }
}
