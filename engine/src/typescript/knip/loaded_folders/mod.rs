//! `typescript-loaded-folders --out <file> --project <folder> --files <list>`: the listed files that production code
//! loads by the folder they are in, so that no import names them: `import()` or `require()` of a path with a fixed
//! folder, of a path that a function of the project gets a folder for, and the folders that `.sequelizerc` names. The
//! answer is `{loaded: [{by, files}]}`, with the file that loads them.
mod exported;
mod loads;
mod paths;
mod sequelize;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::source::read_text;
use crate::typescript::EXTENSIONS;
use crate::typescript::resolve::{mapped_paths, take_unread, with_side_parsed};
use loads::{Helpers, completed, handed_on, has_open_load, loads, through_alias};
use paths::module::Module;
use paths::text::{Tail, Text};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "typescript-loaded-folders";
/// How many functions may hand a folder on before one loads it.
const MAX_ROUNDS: usize = 4;

type Aliases = Vec<(String, Vec<String>)>;
type Loaded = BTreeMap<String, BTreeSet<String>>;

fn is_code(name: &str) -> bool {
    let extension = Path::new(name).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension))
        && ![".d.ts", ".d.mts", ".d.cts"].iter().any(|ending| name.ends_with(ending))
}

fn read_module<R>(file: &Path, run: impl FnOnce(&Module) -> R) -> Option<R> {
    let text = read_text(file)?;
    with_side_parsed(&file.to_string_lossy(), &text, |parsed| run(&Module::of(parsed, file)))
}

struct Project<'p> {
    root: &'p Path,
    names: &'p [String],
    aliases: Aliases,
}

/// The word that a file calling the function has to contain: its name, or that of its module.
struct Wanted {
    words: Vec<String>,
}

impl Wanted {
    fn of(helpers: &Helpers) -> Wanted {
        let words = helpers.keys().flat_map(|(file, start)| {
            let stem = file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let folder = file.parent().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
            let module = if stem == "index" { folder } else { Some(stem) };
            let name = read_module(file, |module| exported::name_at(module, *start)).flatten();
            name.into_iter().chain(module)
        });
        Wanted { words: words.collect() }
    }

    fn is_in(&self, text: &str) -> bool {
        self.words.iter().any(|word| text.contains(word.as_str()))
    }
}

impl Project<'_> {
    /// What `find` answers for every file whose text `is_read` accepts. A file that does not parse loads nothing.
    fn each(
        &self,
        is_read: impl Fn(&str) -> bool + Sync,
        find: impl Fn(&Module) -> Vec<Text> + Sync,
    ) -> Vec<(PathBuf, Text)> {
        let found = self.names.par_iter().flat_map_iter(|name| {
            let file = self.root.join(name);
            let read = || {
                let text = read_text(&file).filter(|text| is_read(text))?;
                with_side_parsed(&file.to_string_lossy(), &text, |parsed| find(&Module::of(parsed, &file)))
            };
            let texts = crate::engine::guard::file(COMMAND, name, read).ok().flatten().unwrap_or_default();
            take_unread();
            texts.into_iter().map(move |text| (file.clone(), text))
        });
        found.collect()
    }

    fn keep(&self, loader: &Path, text: Text, loaded: &mut Loaded) {
        let by = shown(loader, self.root);
        for text in through_alias(text, &self.aliases) {
            let Some(start) = text.loaded_from(self.root) else { continue };
            let files = completed(self.names, self.root, &start, text.tail).into_iter().filter(|name| **name != by);
            loaded.entry(by.clone()).or_default().extend(files.cloned());
        }
    }

    fn loaded(&self) -> Loaded {
        let mut loaded = Loaded::new();
        let mut seen: HashSet<(PathBuf, Text)> = HashSet::new();
        let mut found = self.each(has_open_load, |module| loads(module, self.root));
        for _ in 0..=MAX_ROUNDS {
            let mut helpers = Helpers::new();
            for (file, text) in found {
                if !seen.insert((file.clone(), text.clone())) {
                    continue;
                }
                match &text.start {
                    Some(slot) => helpers.entry((file, slot.function)).or_default().push(text),
                    None => self.keep(&file, text, &mut loaded),
                }
            }
            if helpers.is_empty() {
                break;
            }
            let wanted = Wanted::of(&helpers);
            found = self.each(|text| wanted.is_in(text), |module| handed_on(module, self.root, &helpers));
        }
        for (start, tail) in sequelize::loaded(self.root) {
            let files = match tail {
                Tail::None => sequelize::named(self.names, self.root, &start),
                _ => completed(self.names, self.root, &start, tail),
            };
            loaded.entry(sequelize::FILE.to_string()).or_default().extend(files.into_iter().cloned());
        }
        loaded.retain(|_, files| !files.is_empty());
        loaded
    }
}

fn answer(project: &Path, names: &[String]) -> Value {
    let root = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
    let config = root.join("tsconfig.json");
    let aliases = config.exists().then(|| mapped_paths(&config)).flatten().unwrap_or_default();
    let loaded = Project { root: &root, names, aliases }.loaded();
    let rows: Vec<Value> = loaded.into_iter().map(|(by, files)| json!({ "by": by, "files": files })).collect();
    json!({ "loaded": rows })
}

pub fn run(args: &[String]) {
    let considered = |name: &str| is_code(name) && crate::context::command::inside(name);
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    crate::cli::args::write(&out, &format!("{}\n", answer(&project, &names)));
}
