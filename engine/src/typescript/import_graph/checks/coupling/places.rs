//! The folders of a source root that are counted as one part each.
use crate::project::coupling::stability::{Place, Places};
use crate::project::features::{Role, Roles};
use crate::typescript::import_graph::checks::view::View;
use crate::typescript::runner::layout::roots::{below_root, under_root};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

const WIRING: &str = "composition-root";
/// The name of the part that files directly in the source root make up.
const AT_ROOT: &str = "(root)";

static WIRING_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^composition-root\.[cm]?[jt]sx?$").expect("a file name"));

/// The first folder below the source root.
pub fn package_of(file: &str, root: &str) -> String {
    let below = below_root(file, root).unwrap_or(file);
    below.split_once('/').map_or(AT_ROOT, |(folder, _)| folder).to_string()
}

fn group(name: impl Into<String>) -> Place {
    Place {
        group: name.into(),
        feature: None,
        is_public: false,
        wires: false,
    }
}

/// A file outside the features and the shared code: the composition root and files directly in the folder wire.
fn plain(file: &str, folder: &str) -> Place {
    let inside = below_root(file, folder).unwrap_or(file);
    match inside.split_once('/') {
        Some((first, _)) => Place {
            wires: first == WIRING,
            ..group(under_root(folder, first))
        },
        None => Place {
            wires: true,
            ..group(file)
        },
    }
}

fn place(file: &str, roles: &Roles, root: &str) -> Place {
    if let Role::Feature(feature) = roles.of(file) {
        let folder = file[feature.directory.len() + 1..]
            .split_once('/')
            .map(|(folder, _)| folder);
        let name = folder.map_or(feature.directory.clone(), |folder| {
            format!("{}/{folder}", feature.directory)
        });
        return Place {
            feature: Some(feature.directory),
            is_public: feature.is_public,
            ..group(name)
        };
    }
    if let Some(shared) = roles.shared_folder(file) {
        return group(shared);
    }
    let main = under_root(root, "main");
    let folder = if below_root(file, &main).is_some() { &main } else { root };
    plain(file, folder)
}

pub fn places<'g>(files: &[&'g str], roles: &Roles, root: &str) -> Places<'g> {
    let places = files.iter().map(|file| (*file, place(file, roles, root)));
    Places {
        places: places.collect(),
        noun: "folder",
    }
}

fn lexical(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut clean, part| {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            part => clean.push(part),
        }
        clean
    })
}

/// The files a graph names outside the checkout that are the project's own: one is reached through the installed
/// packages of the project the checkout was made from.
pub struct Outside(HashMap<String, String>);

impl Outside {
    pub fn new(view: &View, root: &Path) -> Result<Outside, String> {
        let targets = view
            .files
            .iter()
            .flat_map(|file| &file.imports)
            .map(|import| import.target);
        let mut outside: Vec<&str> = targets
            .filter(|target| target.starts_with("../") || Path::new(target).is_absolute())
            .collect();
        if outside.is_empty() {
            return Ok(Outside(HashMap::new()));
        }
        outside.sort_unstable();
        outside.dedup();
        let real = |path: &Path| std::fs::canonicalize(path);
        let mut roots = vec![
            lexical(root),
            real(root).map_err(|problem| format!("{}: {problem}", root.display()))?,
        ];
        let installed = real(&root.join("node_modules")).ok();
        roots.extend(installed.and_then(|folder| folder.parent().map(Path::to_path_buf)));
        let in_project = |target: &str| {
            let file = lexical(&root.join(target));
            let below = roots.iter().find_map(|root| file.strip_prefix(root).ok())?;
            Some((target.to_string(), below.to_str()?.replace('\\', "/")))
        };
        Ok(Outside(outside.into_iter().filter_map(in_project).collect()))
    }

    pub fn in_project<'t>(&'t self, target: &'t str) -> &'t str {
        self.0.get(target).map_or(target, String::as_str)
    }
}
