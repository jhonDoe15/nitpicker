//! `typescript-loaded-folders --out <file> --project <folder> --files <list>`: the listed files that production code
//! loads by a path that the code makes, so that no import names them: `import()` or `require()` of a path with a fixed
//! folder, of a path that a function of the project gets a folder for, the folders that `import.meta.glob` and
//! `require.context` go through, and those that `.sequelizerc` names. The
//! answer is `{loaded: [{by, files}]}`, with the file that loads them.
mod bundler;
mod callers;
mod exported;
mod loads;
pub mod packages;
mod paths;
mod sequelize;
mod wanted;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::source::read_text;
use crate::typescript::EXTENSIONS;
use crate::typescript::resolve::{mapped_paths, take_unread, with_side_parsed};
use callers::Callers;
use loads::{Helpers, completed, handed_on, has_open_load, loads, through_alias};
use paths::module::Module;
use paths::text::Text;
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use wanted::{Mentions, Outline, Words};

const COMMAND: &str = "typescript-loaded-folders";
/// How many functions may hand a folder on before one loads it.
const MAX_ROUNDS: usize = 4;

type Aliases = Vec<(String, Vec<String>)>;
type Loaded = BTreeMap<String, BTreeSet<String>>;

fn is_code(name: &str) -> bool {
    let extension = Path::new(name).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension))
        && ![".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|ending| name.ends_with(ending))
}

fn read_module<R>(file: &Path, run: impl FnOnce(&Module) -> R) -> Option<R> {
    let text = read_text(file)?;
    with_side_parsed(&file.to_string_lossy(), &text, |parsed| run(&Module::of(parsed, file)))
}

/// A listed file, read once for all the times that its text is searched.
struct Source<'p> {
    name: &'p str,
    file: PathBuf,
    text: String,
    outline: OnceLock<Outline>,
}

impl Source<'_> {
    fn outline(&self) -> &Outline {
        self.outline.get_or_init(|| Outline::of(&self.text))
    }

    fn mentions(&self, words: &Mentions) -> bool {
        words.is_in(&self.text, self.outline())
    }
}

struct Project<'p> {
    command: &'static str,
    root: &'p Path,
    names: &'p [String],
    sources: Vec<Source<'p>>,
    aliases: Aliases,
}

impl<'p> Project<'p> {
    fn of(command: &'static str, root: &'p Path, names: &'p [String], aliases: Aliases) -> Project<'p> {
        let read = |name: &'p String| {
            let file = root.join(name);
            let text = read_text(&file)?;
            let outline = OnceLock::new();
            Some(Source {
                name,
                file,
                text,
                outline,
            })
        };
        Project {
            command,
            root,
            names,
            sources: names.par_iter().filter_map(read).collect(),
            aliases,
        }
    }

    /// What `find` answers for every file whose text `is_read` accepts. A file that does not parse loads nothing.
    fn each<R: Send>(
        &self,
        is_read: impl Fn(&Source) -> bool + Sync,
        find: impl Fn(&Module) -> Vec<R> + Sync,
    ) -> Vec<(PathBuf, R)> {
        let chosen = self.sources.par_iter().filter(|source| is_read(source));
        let found = chosen.flat_map_iter(|Source { name, file, text, .. }| {
            let read = || with_side_parsed(&file.to_string_lossy(), text, |parsed| find(&Module::of(parsed, file)));
            let texts = crate::engine::guard::file(self.command, name, read)
                .ok()
                .flatten()
                .unwrap_or_default();
            take_unread();
            texts.into_iter().map(move |text| (file.clone(), text))
        });
        found.collect()
    }

    /// The names under which files export what the words name.
    fn exported(&self, is_read: &(dyn Fn(&Source) -> bool + Sync), words: &Words) -> Words {
        let found = self.each(is_read, |module| wanted::exported(module, words).into_iter().collect());
        found.into_iter().map(|(_, word)| word).collect()
    }

    fn keep(&self, loader: &Path, text: Text, loaded: &mut Loaded) {
        let by = shown(loader, self.root);
        for text in through_alias(text, &self.aliases) {
            let Some(start) = text.loaded_from(self.root) else {
                continue;
            };
            let files = completed(self.names, self.root, &start, text.tail)
                .into_iter()
                .filter(|name| **name != by);
            loaded.entry(by.clone()).or_default().extend(files.cloned());
        }
    }

    /// Hands every text that `first` or a call of a function on the way names to `keep`, with the file that names it.
    /// `placed` reads what a call gives to a function of the module at the path.
    fn followed(
        &self,
        first: Vec<(PathBuf, Text)>,
        rounds: usize,
        placed: impl Fn(&Path, Text) -> Vec<Text> + Sync,
        mut keep: impl FnMut(&Path, Text),
    ) {
        let mut seen: FxHashSet<(PathBuf, Text)> = FxHashSet::default();
        let mut found = first;
        let mut callers = Callers::default();
        for _ in 0..=rounds {
            let mut helpers = Helpers::default();
            for (file, text) in found {
                if !seen.insert((file.clone(), text.clone())) {
                    continue;
                }
                match &text.start {
                    Some(slot) => helpers.entry((file, slot.function)).or_default().push(text),
                    None => keep(&file, text),
                }
            }
            if helpers.is_empty() {
                break;
            }
            let words = wanted::words(&helpers, |is_read, words| self.exported(is_read, words));
            let mentions = Mentions::of(&words);
            callers.learn(self, |source| source.mentions(&mentions));
            found = self.each(
                |source| callers.call(source, &helpers) && source.mentions(&mentions),
                |module| {
                    let given = handed_on(module, self.root, &helpers, callers.exports());
                    given
                        .into_iter()
                        .flat_map(|(helper, text)| placed(&helper, text))
                        .collect()
                },
            );
        }
    }

    fn loaded(&self) -> Loaded {
        let mut loaded = Loaded::new();
        let first = self.each(|source| has_open_load(&source.text), |module| loads(module, self.root));
        let placed = |helper: &Path, text| loads::placed(text, helper, self.root);
        self.followed(first, MAX_ROUNDS, placed, |file, text| {
            self.keep(file, text, &mut loaded);
        });
        for (start, tail) in sequelize::loaded(self.root) {
            let files = completed(self.names, self.root, &start, tail);
            loaded
                .entry(sequelize::FILE.to_string())
                .or_default()
                .extend(files.into_iter().cloned());
        }
        loaded.retain(|_, files| !files.is_empty());
        loaded
    }
}

fn answer(project: &Path, names: &[String]) -> Value {
    let root = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
    let config = root.join("tsconfig.json");
    let aliases = config
        .exists()
        .then(|| mapped_paths(&config))
        .flatten()
        .unwrap_or_default();
    let loaded = Project::of(COMMAND, &root, names, aliases).loaded();
    let rows: Vec<Value> = loaded
        .into_iter()
        .map(|(by, files)| json!({ "by": by, "files": files }))
        .collect();
    json!({ "loaded": rows })
}

pub fn run(args: &[String]) {
    let considered = |name: &str| is_code(name) && crate::context::command::inside(name);
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    crate::cli::args::write(&out, &format!("{}\n", answer(&project, &names)));
}
