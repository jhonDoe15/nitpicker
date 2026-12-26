//! `typescript-loaded-packages --out <file> --project <folder> --files <list>`: the packages of the project's
//! manifest that the listed files load by a name that no import spells out: a name in a constant, a table or a list, or
//! one that a function of the project gets, and that goes to `require()`, `import()`, `require.resolve()`,
//! `import.meta.resolve()`, `findPackageJSON()` or into a path below `node_modules`. The answer is
//! `{loaded: [{by, packages}]}`, with the file that names them.
mod name;
mod uses;

use super::{Loaded, Project, is_code};
use crate::cli::typescript::{ListedProject, shown};
use name::PackageName;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const COMMAND: &str = "typescript-loaded-packages";
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];
/// How many functions may hand a name on before one loads it.
const MAX_ROUNDS: usize = 12;

/// The packages that the manifest of a folder names.
fn listed(folder: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(folder.join("package.json")).unwrap_or_default();
    let manifest: Value = serde_json::from_str(&text).unwrap_or_default();
    let names = SECTIONS
        .iter()
        .filter_map(|section| manifest.get(section)?.as_object())
        .flat_map(|names| names.keys());
    names.cloned().collect()
}

/// The packages that the manifests of the project and of the folders around its files name.
fn packages_of(root: &Path, names: &[String]) -> BTreeSet<String> {
    let folders: BTreeSet<&Path> = names
        .iter()
        .flat_map(|name| Path::new(name).ancestors().skip(1))
        .collect();
    folders
        .into_iter()
        .flat_map(|folder| listed(&root.join(folder)))
        .collect()
}

fn answer(folder: &Path, names: &[String]) -> Value {
    let root = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    let packages = packages_of(&root, names);
    let project = Project {
        command: COMMAND,
        root: &root,
        names,
        aliases: Vec::new(),
    };
    let mut loaded = Loaded::new();
    let first = project.each(uses::may_load, |module| uses::named(module, &root));
    project.followed(
        first,
        MAX_ROUNDS,
        |_, text| vec![text],
        |by, text| {
            let Some(name) = PackageName::of(&text) else { return };
            let found = packages.iter().filter(|package| name.stands_for(package));
            loaded.entry(shown(by, &root)).or_default().extend(found.cloned());
        },
    );
    loaded.retain(|_, packages| !packages.is_empty());
    let rows: Vec<Value> = loaded
        .into_iter()
        .map(|(by, packages)| json!({ "by": by, "packages": packages }))
        .collect();
    json!({ "loaded": rows })
}

pub fn run(args: &[String]) {
    let considered = |name: &str| is_code(name) && crate::context::command::inside(name);
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    crate::cli::args::write(&out, &format!("{}\n", answer(&project, &names)));
}
