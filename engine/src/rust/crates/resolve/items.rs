use super::{Cache, Home, Located, Lookup, Model, Place, holder, module_holder, segments};
use crate::engine::source::{SourceFile, parent};
use crate::rust::crates::{manifest, normal, scope};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tree_sitter::Node;

const PATH_SEPARATOR: &str = "::";
const TABLE_MARK: &str = "!";
const UNDECLARED_MARK: &str = "~";

fn mark(scope: &scope::Scope, name: &str) -> &'static str {
    if scope.tables.contains(name) {
        TABLE_MARK
    } else if scope.items.contains(name) {
        ""
    } else {
        UNDECLARED_MARK
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::rust) struct Site {
    pub file: PathBuf,
    pub within: Vec<String>,
    pub owner: Option<String>,
    pub name: String,
}

pub(in crate::rust) struct Standing {
    pub id: String,
    pub rest: Vec<String>,
    pub site: Option<Site>,
}

pub(in crate::rust) fn folded(path: &Path) -> String {
    path.display().to_string().replace(char::is_whitespace, "_")
}

fn joined(parts: &[String]) -> String {
    parts.iter().map(|part| format!("{PATH_SEPARATOR}{part}")).collect()
}

fn named_once(path: &[String]) -> &[String] {
    match path {
        [name, again, _, ..] if name == again => &path[1..],
        _ => path,
    }
}

/// The path of a library item, by its place in `std` where `core` or `alloc` has it.
fn library_path(path: &[String]) -> String {
    let path = named_once(path).join(PATH_SEPARATOR);
    let shared = ["core::", "alloc::"].iter().find_map(|home| path.strip_prefix(home));
    shared.map_or(path.clone(), |rest| format!("std::{rest}"))
}

fn declared_at(home: &Home, path: &[String]) -> Option<Standing> {
    let root = home.package.crates.get(home.root)?;
    let prefix = folded(&root.root);
    let depth = (0..=path.len())
        .rev()
        .find(|depth| root.module(&path[..*depth]).is_some())?;
    let Some((name, rest)) = path[depth..].split_first() else {
        return Some(Standing {
            id: format!("{prefix}{}", joined(path)),
            rest: Vec::new(),
            site: None,
        });
    };
    let module = root.module(&path[..depth])?;
    let file = module.file.clone();
    let mark = mark(&module.scope, name);
    let holds = |depth: &usize| root.module(&path[..*depth]).is_some_and(|module| module.file == file);
    let outermost = (0..=depth).rev().take_while(holds).last().unwrap_or(depth);
    let site = Site {
        file,
        within: path[outermost..depth].to_vec(),
        owner: None,
        name: name.clone(),
    };
    Some(Standing {
        id: format!("{prefix}{}{mark}", joined(&path[..=depth])),
        rest: rest.to_vec(),
        site: Some(site),
    })
}

impl<'f> Model<'f> {
    pub(in crate::rust) fn laid_out(file: &'f SourceFile) -> Model<'f> {
        let package = |path: &Path| manifest::of(path).or_else(|| manifest::assumed(path));
        let located = Rc::new(Located::of(Path::new(&file.path), package));
        let cache = Cache {
            located: located.into(),
            ..Cache::default()
        };
        Model::with_cache(file, Rc::new(cache))
    }

    pub(in crate::rust) fn standing(&self, node: Node<'f>, written: &str) -> Option<Standing> {
        let path = segments(written)?;
        match self.looked_up(node, &path, &[])? {
            Lookup::Found(Place { home: Some(home), path }) => declared_at(&home, &path),
            Lookup::Found(Place { home: None, path }) => Some(Standing {
                id: library_path(&path),
                rest: Vec::new(),
                site: None,
            }),
            Lookup::Absent => None,
            Lookup::Unknown => self.outside_the_tree(node, &path),
        }
    }

    pub(in crate::rust) fn scope_around(&self, node: Node<'f>, written: &str) -> Option<Node<'f>> {
        let path = segments(written)?;
        let first = path
            .first()
            .filter(|first| !["Self", "$crate"].contains(&first.as_str()))?;
        let mut block = holder(node)?;
        while !module_holder(block) {
            let scope = self.lexical(block);
            if scope.items.contains(first) {
                return None;
            }
            if scope.imports.contains_key(first) || !scope.globs.is_empty() {
                return Some(block);
            }
            block = holder(parent(block)?)?;
        }
        Some(block)
    }

    pub(in crate::rust) fn modules_around(&self, node: Node<'f>) -> Option<(Node<'f>, Vec<String>)> {
        let mut module = holder(node)?;
        while !module_holder(module) {
            module = holder(parent(module)?)?;
        }
        let mut within = Vec::new();
        let mut at = Some(module);
        while let Some(inner) = at {
            if let Some(name) = inner.child_by_field_name("name").filter(|_| inner.kind() == "mod_item") {
                within.push(scope::plain(self.file.text_of(name)));
            }
            at = parent(inner);
        }
        within.reverse();
        Some((module, within))
    }

    fn outside_the_tree(&self, node: Node<'f>, path: &[String]) -> Option<Standing> {
        let (name, rest) = path.split_first()?;
        let (module, within) = self.modules_around(node)?;
        if self.located.home.is_some() || !self.lexical(module).items.contains(name) {
            return None;
        }
        let file = normal(Path::new(&self.file.path));
        let id = format!("{}{}{PATH_SEPARATOR}{name}", folded(&file), joined(&within));
        Some(Standing {
            id,
            rest: rest.to_vec(),
            site: Some(Site {
                file,
                within,
                owner: None,
                name: name.clone(),
            }),
        })
    }
}
