//! `typescript-module-links --request <file> --out <file>`: what each module imports, re-exports and reads, with the
//! files its module names stand for, as the test-only export scan of the Node analyzer reads them. The request is
//! `{files, paths}`. Answered are these files, those that their names lead to, and from there on those that a
//! re-export leads to. A file that does not parse cleanly is left out, and Node reads it.
//! With `"graph": true` the answer also holds, for each file, the links it passes on and uses, the chains of its
//! re-exports, and the declarations that its references and its whole surface reach.
//! With `"scan": {entries, support, public, production}`, lists of files that are among `files`, the answer also holds
//! what the scan asks about a whole project (`scan.rs`).
mod graph;
mod linked;
mod members;
mod scan;
#[cfg(test)]
mod tests;

use crate::cli::args::{self, Args};
use crate::engine::source::read_text;
use crate::typescript::resolve::{Modules, Resolution, with_side_parsed};
use crate::typescript::structure::reuse::modules::{Exports, Import, dynamic_imports, exports, imports};
use crate::typescript::tree::Tree;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "typescript-module-links";
const CODE: &[&str] = &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

type Paths = HashMap<String, Vec<String>>;

#[derive(Deserialize)]
struct Request {
    files: Vec<String>,
    paths: Paths,
    #[serde(default)]
    graph: bool,
    scan: Option<scan::Asked>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    imports: Vec<Import>,
    dynamic_imports: Vec<String>,
    exports: Exports,
    members: members::Members,
    /// The file each module name stands for; a name that leads to none is not listed.
    sources: BTreeMap<String, String>,
}

fn is_readable(file: &str) -> bool {
    CODE.iter().any(|ending| file.ends_with(ending)) && !file.ends_with(".d.ts")
}

fn package_name(specifier: &str) -> &str {
    let parts = if specifier.starts_with('@') { 2 } else { 1 };
    let end = specifier
        .match_indices('/')
        .nth(parts - 1)
        .map_or(specifier.len(), |(at, _)| at);
    &specifier[..end]
}

fn workspace_source(specifier: &str, containing: &Path, paths: &Paths) -> Option<PathBuf> {
    if let Some(exact) = paths.get(specifier).and_then(|targets| targets.first()) {
        return Some(PathBuf::from(exact));
    }
    let name = package_name(specifier);
    let subpath = specifier.get(name.len() + 1..).unwrap_or_default();
    let patterns = paths.get(&format!("{name}/*"))?;
    patterns.iter().find_map(|pattern| {
        let candidate = pattern.replacen('*', subpath, 1);
        match Modules::shared().resolution(&candidate, containing) {
            Resolution::File(file) => Some(file),
            _ => None,
        }
    })
}

fn target(specifier: &str, containing: &Path, paths: &Paths) -> Option<PathBuf> {
    match Modules::shared().resolution(specifier, containing) {
        Resolution::File(file) | Resolution::Package(Some(file)) => Some(file),
        Resolution::Package(None) => workspace_source(specifier, containing, paths),
        Resolution::Unknown => None,
    }
}

fn sources(links: &Facts, containing: &Path, paths: &Paths) -> BTreeMap<String, String> {
    let named = links.imports.iter().map(|import| &import.specifier);
    let reexported = links.exports.reexports.iter().map(|reexport| &reexport.specifier);
    let namespaced = links.exports.namespaces.iter().map(|namespace| &namespace.specifier);
    named
        .chain(reexported)
        .chain(namespaced)
        .chain(&links.dynamic_imports)
        .filter_map(|specifier| {
            let file = target(specifier, containing, paths)?;
            Some((specifier.clone(), file.to_string_lossy().into_owned()))
        })
        .collect()
}

fn read(file: &str, paths: &Paths) -> Option<Facts> {
    let path = Path::new(file);
    let text = read_text(path)?;
    let mut links = with_side_parsed(file, &text, |parsed| {
        let tree = Tree::of(parsed.program);
        let imports = imports(parsed);
        let exports = exports(parsed);
        let bound = imports.iter().flat_map(|import| {
            let named = import.named.iter().map(|named| named.local.as_str());
            let others = [&import.default_name, &import.namespace_name];
            named.chain(others.into_iter().flatten().map(String::as_str))
        });
        let renamed = exports
            .aliases
            .iter()
            .flat_map(|alias| [alias.local.as_str(), alias.exported.as_str()]);
        let wanted: HashSet<&str> = bound.chain(renamed).collect();
        Facts {
            members: members::of(parsed, &tree, &wanted),
            dynamic_imports: dynamic_imports(parsed.halves, &tree),
            imports,
            exports,
            sources: BTreeMap::new(),
        }
    })?;
    links.sources = sources(&links, path, paths);
    Some(links)
}

/// The files that a module may pass one of its exports on to.
fn reexported(links: &Facts) -> Vec<String> {
    let Exports {
        aliases,
        locals,
        namespaces,
        reexports,
    } = &links.exports;
    let passed: HashSet<&str> = locals
        .iter()
        .chain(aliases)
        .flat_map(|export| [export.local.as_str(), export.exported.as_str()])
        .collect();
    let imported = links.imports.iter().filter(|import| {
        let named = import.named.iter().map(|named| named.local.as_str());
        let others = [&import.default_name, &import.namespace_name];
        let mut bound = named.chain(others.into_iter().flatten().map(String::as_str));
        bound.any(|name| passed.contains(name))
    });
    imported
        .map(|import| &import.specifier)
        .chain(reexports.iter().map(|reexport| &reexport.specifier))
        .chain(namespaces.iter().map(|namespace| &namespace.specifier))
        .filter_map(|specifier| links.sources.get(specifier).cloned())
        .collect()
}

/// The facts of the files and of those they lead to, and the files that did not parse cleanly.
fn walk(files: &[String], paths: &Paths) -> (BTreeMap<String, Facts>, Vec<String>) {
    let (mut seen, mut found, mut unread) = (HashSet::new(), BTreeMap::new(), Vec::new());
    let mut pending: Vec<String> = files.to_vec();
    let mut listed = true;
    while !pending.is_empty() {
        pending.retain(|file| is_readable(file) && seen.insert(file.clone()));
        let answered: Vec<(&String, Option<Facts>)> =
            pending.par_iter().map(|file| (file, read(file, paths))).collect();
        let mut fresh = Vec::new();
        for (file, links) in answered {
            match links {
                Some(links) => fresh.push((file.clone(), links)),
                None => unread.push(file.clone()),
            }
        }
        let read = fresh;
        pending = read
            .iter()
            .flat_map(|(_, links)| match listed {
                true => links.sources.values().cloned().collect(),
                false => reexported(links),
            })
            .collect();
        listed = false;
        found.extend(read);
    }
    (found, unread)
}

fn linked_modules(found: &BTreeMap<String, Facts>) -> BTreeMap<&str, graph::Module> {
    let linked = found.iter().map(|(file, facts)| (file.as_str(), linked::module(facts)));
    linked.collect()
}

/// What the re-export graph answers for each file.
fn walked(modules: &BTreeMap<&str, graph::Module>) -> serde_json::Value {
    let none = graph::Module::default();
    let walk = graph::Graph {
        module_of: |file: &str| modules.get(file).unwrap_or(&none),
    };
    let sorted = |used: HashSet<graph::Declared>| used.into_iter().collect::<BTreeSet<_>>();
    let answers = modules.iter().map(|(file, module)| {
        let used = walk.used_by(&module.references);
        let chains: Vec<_> = walk
            .chains_of(file)
            .into_iter()
            .map(|chain| {
                let node = chain.node;
                let covered = graph::is_covered(&used, &node.file, &node.name);
                (
                    chain.host_file,
                    chain.host_name,
                    node.file,
                    node.name,
                    node.via_import,
                    covered,
                )
            })
            .collect();
        let answer = serde_json::json!({
            "module": module,
            "chains": chains,
            "used": sorted(used),
            "surface": sorted(walk.surface_of([*file])),
        });
        (*file, answer)
    });
    serde_json::json!(answers.collect::<BTreeMap<_, _>>())
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let request = arguments.required(request, "--request");
    let out = arguments.required(out, "--out");
    let request: Request = serde_json::from_str(&args::read(&request))
        .unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: cannot read the request: {problem}")));
    let (found, unread) = walk(&request.files, &request.paths);
    let asked = request.graph || request.scan.is_some();
    let modules = asked.then(|| linked_modules(&found));
    let graph = modules.as_ref().filter(|_| request.graph).map(walked);
    let answer = match (&request.scan, &modules) {
        (Some(asked), Some(modules)) => {
            serde_json::json!({ "scan": asked.answer(modules), "unread": unread })
        }
        _ => serde_json::json!({ "modules": found, "graph": graph, "unread": unread }),
    };
    let written = serde_json::to_string(&answer)
        .map_err(std::io::Error::from)
        .and_then(|text| std::fs::write(&out, text));
    written.unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: cannot write {out}: {problem}")));
}
