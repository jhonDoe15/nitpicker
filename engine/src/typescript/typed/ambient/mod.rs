//! The type check of a package under a parent tsconfig loads the ambient files that config includes, and with them
//! every module they import. Most of those change nothing in the package. This opens the package with only the files
//! that can: those that declare globals, those that augment a module the package's own program holds, and those that
//! ask for a library it lacks. The files keep the order they have in the whole program. The graph of the ambient
//! files is loaded and sorted once per run.
//! Whenever something does not fit, the caller opens the config as it was written.
mod facts;
mod graph;
mod packages;

use crate::typescript::types::server::{Project, Server};
use graph::listed::{Listed, graph_config, graph_for, is_library, shared_options};
use graph::{Graph, Need};
use packages::{Homes, types_folder};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How often files are added before the whole config is opened after all: each round can load more modules.
const ROUNDS: usize = 6;

/// The share of the graph, in percent, from which on leaving the rest out saves less than another round costs.
const NEARLY_ALL: usize = 90;

/// What the caller says about the ambient files of a package's config.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub(super) struct Ambient {
    /// Every ambient file of the parent tsconfig, absolute.
    pub files: Vec<String>,
    /// The folder of the parent tsconfig.
    pub folder: PathBuf,
    /// Where to write the config that lists the graph, in that folder. The caller removes it.
    pub graph: PathBuf,
    /// Where to write the package's narrowed config, beside the package's own. The caller removes it.
    pub narrowed: PathBuf,
}

/// The program opened for a package, with the names of its files.
pub(super) struct Opened {
    pub project: Project,
    pub files: Vec<String>,
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Whether the package has type packages of its own under a name the graph asks for: the compiler takes those, so the
/// graph, which was listed without them, says nothing about this package.
fn has_own_types(graph: &Graph, folder: &Path, end: &Path) -> bool {
    let own = folder
        .ancestors()
        .take_while(|parent| *parent != end)
        .map(|parent| parent.join("node_modules/@types"));
    own.filter(|types| types.is_dir())
        .any(|types| graph.types.iter().any(|name| types.join(types_folder(name)).exists()))
}

struct Loaded {
    files: HashSet<String>,
    packages: HashSet<String>,
}

impl Loaded {
    fn of(files: &[String], homes: &mut Homes) -> Loaded {
        let sources = files.iter().filter(|file| !file.starts_with("bundled:"));
        Loaded {
            files: files.iter().cloned().collect(),
            packages: sources.filter_map(|file| homes.of(file)).collect(),
        }
    }

    fn lacks_library(&self, name: &str) -> bool {
        let end = format!("/lib.{name}.d.ts");
        !self.files.iter().any(|file| file.ends_with(&end))
    }

    fn needs_any(&self, needs: &[Need]) -> bool {
        needs.iter().any(|need| self.needs(need))
    }

    fn needs(&self, need: &Need) -> bool {
        match need {
            Need::Always => true,
            Need::Package(names) => !self.packages.is_disjoint(names),
            Need::NoLibrary(name) => self.lacks_library(name),
        }
    }
}

/// Whether the file is the package's own source, whose errors are reported.
fn is_own(file: &str, folder: &Path) -> bool {
    Path::new(file)
        .strip_prefix(folder)
        .is_ok_and(|inside| !inside.components().any(|part| part.as_os_str() == "node_modules"))
}

/// Whether the ambient files bring sources of the package into its program that the narrowed one lacks: those they
/// import, and the ones that the package's `paths` put in the place of its installed self.
fn loses_own_sources(graph: &Graph, loaded: &Loaded, project: &Project, folder: &Path) -> bool {
    let missing = |file: &str| !loaded.files.contains(file);
    let mapped = project.options["paths"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(pattern, _)| !pattern.contains('*') && graph.homes.contains(&Some(packages::named(pattern))));
    let mut targets = mapped
        .filter_map(|(_, targets)| targets[0].as_str())
        .map(|target| graph::normalized(&folder.join(target)));
    graph.files.iter().any(|file| is_own(file, folder) && missing(file))
        || targets.any(|target| Path::new(&target).is_file() && missing(&target))
}

struct Narrowing<'n> {
    config: Map<String, Value>,
    folder: &'n Path,
    compiler: &'n Path,
    ambient: &'n Ambient,
    listed: Arc<Listed>,
}

impl Narrowing<'_> {
    fn open(&self, server: &mut Server, chosen: &BTreeSet<usize>) -> Result<Option<Opened>, String> {
        let graph = &self.listed.graph;
        let mut roots: Vec<usize> = chosen.iter().copied().collect();
        roots.sort_by_key(|at| graph.order.turn(*at));
        let files: Vec<&String> = roots.into_iter().map(|at| &graph.files[at]).collect();
        let mut config = self.config.clone();
        config.insert("files".to_string(), json!(files));
        if std::fs::write(&self.ambient.narrowed, Value::from(config).to_string()).is_err() {
            return Ok(None);
        }
        let project = server.open(&slashed(&self.ambient.narrowed))?;
        let files = server.source_file_names(&project)?;
        let fits = project.root_files.is_some_and(|count| count > 0) && shared_options(&project) == self.listed.options;
        Ok(fits.then_some(Opened { project, files }))
    }

    /// The files of the graph whose needs `wanted` says yes to.
    fn needed(&self, wanted: impl Fn(&[Need]) -> bool) -> BTreeSet<usize> {
        self.listed
            .graph
            .needs
            .iter()
            .filter(|(_, needs)| wanted(needs))
            .map(|(at, _)| *at)
            .collect()
    }

    /// The files to begin with: those every program needs, those of the packages that the manifests name, those that
    /// augment one of them, and all that these load in turn. A guess too many only loads what the whole config loads as
    /// well; one too few costs another round.
    fn first(&self) -> BTreeSet<usize> {
        let graph = &self.listed.graph;
        let mut guessed = packages::depended_on(self.folder);
        let homes = |at: usize| graph.homes[at].as_ref();
        let mut found: BTreeSet<usize> = (0..graph.files.len())
            .filter(|at| homes(*at).is_some_and(|home| guessed.contains(home)))
            .collect();
        loop {
            let known = found.len();
            found.extend(self.needed(|needs| {
                needs.iter().any(|need| match need {
                    Need::Always => true,
                    Need::Package(names) => !guessed.is_disjoint(names),
                    Need::NoLibrary(_) => false,
                })
            }));
            graph.order.follow(&mut found);
            if found.len() == known {
                return found;
            }
            guessed.extend(found.iter().filter_map(|at| homes(*at)).cloned());
        }
    }

    /// What the program lacks: the files whose needs it meets, and when it has the files of the graph in another
    /// order, all of those, so that each can be named in its turn. None when nothing is left to add.
    fn lacking(&self, opened: &Opened, loaded: &Loaded, chosen: &BTreeSet<usize>) -> Option<BTreeSet<usize>> {
        let graph = &self.listed.graph;
        let mut lacking = self.needed(|needs| loaded.needs_any(needs));
        lacking.retain(|at| !loaded.files.contains(&graph.files[*at]));
        let sources = || opened.files.iter().filter(|file| !is_library(file, self.compiler));
        if !graph.order.is_kept(sources()) {
            lacking.extend(sources().filter_map(|file| graph.order.place(file)));
            lacking.retain(|at| !chosen.contains(at));
            return (!lacking.is_empty()).then_some(lacking);
        }
        Some(lacking)
    }

    fn opened(&self, server: &mut Server) -> Result<Option<Opened>, String> {
        let graph = &self.listed.graph;
        let mut homes = Homes::default();
        let mut chosen = self.first();
        if chosen.len() * 100 >= graph.files.len() * NEARLY_ALL {
            return Ok(None);
        }
        for _ in 0..ROUNDS {
            if !chosen.iter().all(|at| Path::new(&graph.files[*at]).is_file()) {
                return Ok(None);
            }
            let Some(opened) = self.open(server, &chosen)? else {
                return Ok(None);
            };
            let loaded = Loaded::of(&opened.files, &mut homes);
            let Some(lacking) = self.lacking(&opened, &loaded, &chosen) else {
                return Ok(None);
            };
            if lacking.is_empty() {
                return Ok((!loses_own_sources(graph, &loaded, &opened.project, self.folder)).then_some(opened));
            }
            chosen.extend(lacking);
        }
        Ok(None)
    }
}

/// Whether the config names the ambient files and nothing else, all of them outside the package. The graph says
/// nothing about where another file, or one the package includes itself, comes in the program.
fn names_only(config: &Map<String, Value>, folder: &Path, ambient: &Ambient) -> bool {
    let known: Vec<PathBuf> = ambient.files.iter().map(PathBuf::from).collect();
    let listed = config.get("files").and_then(Value::as_array).into_iter().flatten();
    let named: Vec<PathBuf> = listed
        .filter_map(Value::as_str)
        .map(|file| graph::normalized(&folder.join(file)).into())
        .collect();
    !known.is_empty() && named == known && !known.iter().any(|file| file.starts_with(folder))
}

/// The package's program without the ambient files that change nothing in it, or none when the config has to be opened
/// as it is. An error means the compiler no longer answers.
pub(super) fn narrowed(
    server: &mut Server,
    compiler: &Path,
    project: &str,
    ambient: &Ambient,
) -> Result<Option<Opened>, String> {
    let read = crate::engine::encoding::read_typescript(project)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let (Some(Value::Object(config)), Some(folder)) = (read, Path::new(project).parent()) else {
        return Ok(None);
    };
    let Some(written) = graph_config(&config, folder, ambient) else {
        return Ok(None);
    };
    if !names_only(&config, folder, ambient) {
        return Ok(None);
    }
    let compiler = compiler.canonicalize().unwrap_or_else(|_| compiler.to_path_buf());
    let Some(listed) = graph_for(server, &compiler, &written, ambient)? else {
        return Ok(None);
    };
    if listed.graph.needs.len() == listed.graph.files.len() || has_own_types(&listed.graph, folder, &ambient.folder) {
        return Ok(None);
    }
    Narrowing {
        config,
        folder,
        compiler: &compiler,
        ambient,
        listed,
    }
    .opened(server)
}

#[cfg(test)]
mod tests;
