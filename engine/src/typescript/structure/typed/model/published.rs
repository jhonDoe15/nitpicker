//! What the entry files of published packages let others import, followed through re-exports.
use super::super::workspace::Workspace;
use super::super::workspace::entries::Sources;
use super::super::workspace::places::{Places, joined, matching};
use crate::typescript::resolve::{Modules, Resolution};
use crate::typescript::sibling_files::text::{replace_first_star, resolve};
use crate::typescript::sibling_files::walk::is_code_file;
use crate::typescript::structure::reuse::modules::{self, DEFAULT_EXPORT, Exports, Import};
use crate::typescript::structure::reuse::references::Names;
use crate::typescript::tree::Tree;
use crate::typescript::with_parsed;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// All exports of a module, and all but the default one.
const EVERYTHING: &str = "<everything>";
const NAMED_EXPORTS: &str = "<named exports>";

/// An export that another module declares. One without a name of its own is `export *`.
struct Link {
    exported: Option<String>,
    source: String,
    imported: String,
}

type Export = (String, String);

struct Resolver<'r> {
    modules: &'static Modules,
    /// The source file, or the globs of them, that each package of the workspace stands for.
    paths: HashMap<&'r str, &'r [String]>,
}

fn package_name(specifier: &str) -> &str {
    let parts = if specifier.starts_with('@') { 2 } else { 1 };
    let end = specifier.match_indices('/').nth(parts - 1);
    &specifier[..end.map_or(specifier.len(), |(at, _)| at)]
}

impl Resolver<'_> {
    /// The source of a package whose built files are not there.
    fn in_workspace(&self, specifier: &str, from: &Path) -> Option<String> {
        if let Some([file, ..]) = self.paths.get(specifier) {
            return Some(file.clone());
        }
        let name = package_name(specifier);
        let below: Vec<u16> = specifier
            .get(name.len() + 1..)
            .unwrap_or_default()
            .encode_utf16()
            .collect();
        let globs = self.paths.get(format!("{name}/*").as_str())?;
        globs.iter().find_map(|glob| {
            let glob: Vec<u16> = glob.encode_utf16().collect();
            let candidate = String::from_utf16_lossy(&replace_first_star(&glob, &below));
            match self.modules.resolution(&candidate, from) {
                Resolution::File(file) => Some(file.to_string_lossy().replace('\\', "/")),
                _ => None,
            }
        })
    }

    fn file(&self, specifier: &str, from: &str) -> Option<String> {
        let from = Path::new(from);
        match self.modules.resolution(specifier, from) {
            Resolution::File(file) | Resolution::Package(Some(file)) => Some(file.to_string_lossy().replace('\\', "/")),
            Resolution::Package(None) => self.in_workspace(specifier, from),
            Resolution::Unknown => None,
        }
    }
}

/// What each imported name stands for: the module and the name it has there.
fn bindings(imports: &[Import]) -> HashMap<&str, (&str, &str)> {
    let mut found = HashMap::new();
    for import in imports {
        let default = import.default_name.iter().map(|local| (local, DEFAULT_EXPORT));
        let whole = import.namespace_name.iter().map(|local| (local, EVERYTHING));
        let named = import.named.iter().map(|name| (&name.local, name.imported.as_str()));
        let names = default.chain(whole).chain(named);
        found.extend(names.map(|(local, name)| (local.as_str(), (import.specifier.as_str(), name))));
    }
    found
}

/// The imported names a module only hands on: exported, also through `export const a = b`, and read nowhere else.
fn handed_on<'n>(exports: &'n Exports, imports: &[Import], mut used: HashSet<&'n str>) -> Vec<Link> {
    loop {
        let more: Vec<&str> = (exports.aliases.iter())
            .filter(|alias| used.contains(alias.exported.as_str()) && !used.contains(alias.local.as_str()))
            .map(|alias| alias.local.as_str())
            .collect();
        if more.is_empty() {
            break;
        }
        used.extend(more);
    }
    let mut locals: HashMap<&str, &str> = HashMap::new();
    for alias in &exports.aliases {
        locals.entry(&alias.exported).or_insert(&alias.local);
    }
    let bindings = bindings(imports);
    let links = exports.locals.iter().chain(&exports.aliases).filter_map(|export| {
        let mut seen = HashSet::from([export.local.as_str()]);
        let mut root = export.local.as_str();
        while let Some(next) = locals.get(root).filter(|next| seen.insert(**next)) {
            root = next;
        }
        let (specifier, imported) = bindings.get(root).filter(|_| !used.contains(root))?;
        Some(Link {
            exported: Some(export.exported.clone()),
            source: (*specifier).to_string(),
            imported: (*imported).to_string(),
        })
    });
    links.collect()
}

/// The exports of a module that another one declares, with the names of those modules as written.
fn written(file: &str) -> Vec<Link> {
    let Some(bytes) = is_code_file(file).then(|| std::fs::read(file).ok()).flatten() else {
        return Vec::new();
    };
    let text = crate::engine::encoding::typescript_lossy(&bytes);
    with_parsed(file, &text, |parsed| {
        if !parsed.has_tree {
            return Vec::new();
        }
        let exports = modules::exports(parsed);
        let aliased = modules::alias_reads(parsed);
        let names = Names::of(&Tree::of(parsed.program));
        let read = names.references.iter().filter(|(at, _)| !aliased.contains(at));
        let mut links = Vec::new();
        for reexport in &exports.reexports {
            let link = |exported: Option<String>, imported: &str| Link {
                exported,
                source: reexport.specifier.clone(),
                imported: imported.to_string(),
            };
            if reexport.star {
                links.push(link(None, NAMED_EXPORTS));
            }
            links.extend(
                reexport
                    .names
                    .iter()
                    .map(|name| link(Some(name.exported.clone()), &name.imported)),
            );
        }
        links.extend(exports.namespaces.iter().map(|namespace| Link {
            exported: Some(namespace.name.clone()),
            source: namespace.specifier.clone(),
            imported: EVERYTHING.to_string(),
        }));
        links.extend(handed_on(
            &exports,
            &modules::imports(parsed),
            read.map(|(_, name)| *name).collect(),
        ));
        links
    })
}

/// Whether the module itself may declare an export, and what else the export may be.
fn expanded(name: &str, links: &[Link]) -> (bool, Vec<Export>) {
    let target = |link: &Link| (link.source.clone(), link.imported.clone());
    if name == EVERYTHING || name == NAMED_EXPORTS {
        let handed =
            (links.iter()).filter(|link| !(name == NAMED_EXPORTS && link.exported.as_deref() == Some(DEFAULT_EXPORT)));
        return (true, handed.map(target).collect());
    }
    let named: Vec<Export> = (links.iter())
        .filter(|link| link.exported.as_deref() == Some(name))
        .map(target)
        .collect();
    if !named.is_empty() {
        return (false, named);
    }
    let stars = (links.iter()).filter(|link| link.exported.is_none() && name != DEFAULT_EXPORT);
    (
        true,
        stars.map(|link| (link.source.clone(), name.to_string())).collect(),
    )
}

/// The entry files of the published packages. None of them means that nothing is published.
pub fn entry_files(places: &Places, workspace: &Workspace, sources: &Sources) -> Result<Vec<String>, String> {
    let root = &places.root;
    if !workspace.packages.iter().any(|package| package.published) {
        return Ok(Vec::new());
    }
    let configured = (places.project().layout.entry_points.iter()).map(|glob| joined(root, glob));
    let public = (workspace.packages.iter())
        .filter(|package| package.published || package.manifest.get("exports").is_some())
        .filter(|package| sources.may_reach(package, root))
        .flat_map(|package| sources.public(package));
    let globs: Vec<String> = configured.chain(public).collect();
    let files = places.code_below(&[root])?;
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let entries = matching(&files, &globs, |file| file.to_string())?;
    let is_published = |file: &&str| workspace.owner(file).is_some_and(|package| package.published);
    Ok(entries.into_iter().filter(is_published).map(String::from).collect())
}

/// The exports that users of the published packages can import, by the module that declares each.
pub struct Surface(HashSet<Export>);

impl Surface {
    pub fn of(entries: &[String], packages: &[(String, Vec<String>)]) -> Surface {
        let resolver = Resolver {
            modules: Modules::shared(),
            paths: packages
                .iter()
                .map(|(name, files)| (name.as_str(), files.as_slice()))
                .collect(),
        };
        let links_of = |file: &String| {
            let resolved = written(file).into_iter().filter_map(|link| {
                let source = resolver.file(&link.source, file)?;
                Some(Link { source, ..link })
            });
            (file.clone(), resolved.collect::<Vec<_>>())
        };
        let mut links: HashMap<String, Vec<Link>> = HashMap::new();
        let mut seen: HashSet<Export> = HashSet::new();
        let mut declared = HashSet::new();
        let mut pending: Vec<Export> = entries
            .iter()
            .map(|file| (resolve("/", file), EVERYTHING.to_string()))
            .collect();
        while !pending.is_empty() {
            pending.retain(|export| seen.insert(export.clone()));
            let unread: HashSet<String> = (pending.iter().map(|(file, _)| file))
                .filter(|file| !links.contains_key(*file))
                .cloned()
                .collect();
            links.par_extend(unread.par_iter().map(links_of));
            let mut next = Vec::new();
            for export in pending {
                let (is_declared, more) = expanded(&export.1, &links[&export.0]);
                next.extend(more);
                if is_declared {
                    declared.insert(export);
                }
            }
            pending = next;
        }
        Surface(declared)
    }

    fn has(&self, file: &str, name: &str) -> bool {
        self.0.contains(&(file.to_string(), name.to_string()))
    }

    pub fn covers(&self, file: &str, name: &str) -> bool {
        self.has(file, name) || self.has(file, EVERYTHING) || (name != DEFAULT_EXPORT && self.has(file, NAMED_EXPORTS))
    }

    /// Whether importing the module as a whole gives its users what it exports.
    pub fn covers_module(&self, file: &str) -> bool {
        self.has(file, EVERYTHING) || self.has(file, NAMED_EXPORTS)
    }
}
