//! What one file declares: modules with and without `#[cfg(test)]`, files it includes, and macros that declare a
//! module under a name they are handed.
use super::module_of;
use super::written::{self, Declaration};
use crate::engine::source::{SourceFile, named_children, walk};
use crate::rust::crates::listed::Listed;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

#[derive(Default)]
pub struct Found {
    pub test: Vec<PathBuf>,
    pub production: HashSet<PathBuf>,
    /// The macros of the file whose body declares a module by a name or path of the call.
    pub loaders: Vec<String>,
    /// The names and files handed to a macro outside test code, as modules, with the name of the macro.
    pub handed: Vec<(String, PathBuf)>,
}

impl Found {
    fn add(&mut self, module: PathBuf, test: bool) {
        if test {
            self.test.push(module);
        } else {
            self.production.insert(module);
        }
    }
}

/// Where a declaration looks for its file: `beside` for a written path, `below` for a name.
#[derive(Clone)]
struct Place {
    beside: PathBuf,
    below: PathBuf,
    test: bool,
}

impl Place {
    /// A file reached by `#[path]` finds its modules in its own folder, which its name does not show. When both folders
    /// hold the module, production code counts as using both.
    fn named(&self, name: &str) -> Vec<PathBuf> {
        let exists =
            |folder: &Path| folder.join(format!("{name}.rs")).is_file() || folder.join(name).join("mod.rs").is_file();
        let (below, beside) = (self.below.join(name), self.beside.join(name));
        if below == beside || !exists(&self.beside) {
            return vec![below];
        }
        match exists(&self.below) {
            false => vec![beside],
            true if self.test => vec![below],
            true => vec![below, beside],
        }
    }

    fn add(&self, name: &str, attributes: &[&str], found: &mut Found) {
        let (paths, by_name) = written::paths(attributes);
        let named = if by_name { self.named(name) } else { Vec::new() };
        for path in paths.iter().map(|path| self.beside.join(path)).chain(named) {
            found.add(module_of(&path), self.test);
        }
    }
}

pub fn of(listed: &Listed, path: &Path, crate_root: bool) -> Option<Found> {
    let file = listed
        .file()
        .filter(|file| crate::engine::guard::within_limit(&file.tree))?;
    let beside = path.parent()?.to_path_buf();
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    let holds_beside = crate_root || matches!(stem, "mod" | "lib" | "main");
    let below = if holds_beside {
        beside.clone()
    } else {
        beside.join(stem)
    };
    let root = file.tree.root_node();
    let mut found = Found::default();
    let place = Place {
        beside,
        below,
        test: crate::rust::structure::inner_test(file, root),
    };
    items(file, root, &place, &mut found);
    if !place.test {
        elsewhere(file, root, &place, &mut found);
    }
    Some(found)
}

fn items(file: &SourceFile, holder: Node, place: &Place, found: &mut Found) {
    for item in named_children(holder) {
        let attributes = crate::rust::attributes(file, item);
        let place = Place {
            test: place.test || crate::rust::is_test(&attributes),
            ..place.clone()
        };
        match item.kind() {
            "mod_item" => module(file, item, &attributes, &place, found),
            "macro_definition" => defined(file, item, &place, found),
            "macro_invocation" => called(file, item, &place, found),
            "expression_statement" => {
                for call in named_children(item)
                    .into_iter()
                    .filter(|child| child.kind() == "macro_invocation")
                {
                    called(file, call, &place, found);
                }
            }
            _ => {}
        }
    }
}

fn module(file: &SourceFile, item: Node, attributes: &[&str], place: &Place, found: &mut Found) {
    let Some(name) = item.child_by_field_name("name") else {
        return;
    };
    let name = file.text_of(name).trim_start_matches("r#");
    let Some(body) = item.child_by_field_name("body") else {
        place.add(name, attributes, found);
        return;
    };
    let (paths, _) = written::paths(attributes);
    let folder = paths
        .first()
        .map_or_else(|| place.below.join(name), |path| place.beside.join(path));
    let test = place.test || crate::rust::structure::inner_test(file, body);
    items(
        file,
        body,
        &Place {
            beside: folder.clone(),
            below: folder,
            test,
        },
        found,
    );
}

fn scanned(text: &str, place: &Place, found: &mut Found) {
    for Declaration { attributes, name } in written::declarations(text)
        .into_iter()
        .filter(|one| !one.name.starts_with('$'))
    {
        let test = place.test || crate::rust::is_test(&attributes);
        Place { test, ..place.clone() }.add(name, &attributes, found);
    }
}

fn defined(file: &SourceFile, item: Node, place: &Place, found: &mut Found) {
    let text = file.text_of(item);
    scanned(text, place, found);
    let loads = |one: &Declaration| one.is_handed_over() && !crate::rust::is_test(&one.attributes);
    if let Some(name) = item
        .child_by_field_name("name")
        .filter(|_| written::declarations(text).iter().any(loads))
    {
        found.loaders.push(file.text_of(name).to_string());
    }
}

fn called(file: &SourceFile, call: Node, place: &Place, found: &mut Found) {
    scanned(file.text_of(call), place, found);
    let Some(name) = call.child_by_field_name("macro").filter(|_| !place.test) else {
        return;
    };
    let name = file.text_of(name).rsplit("::").next().unwrap_or_default().trim();
    let mut hand = |module: PathBuf| found.handed.push((name.to_string(), module_of(&module)));
    for part in named_children(call)
        .into_iter()
        .filter(|part| part.kind() == "token_tree")
    {
        walk(part, |token| match token.kind() {
            "identifier" => {
                let module = file.text_of(token).trim_start_matches("r#");
                hand(place.below.join(module));
                hand(place.beside.join(module));
            }
            "string_literal" | "raw_string_literal" => {
                if let Some(path) = written::string(file.text_of(token)).filter(|path| path.ends_with(".rs")) {
                    hand(place.beside.join(path));
                }
            }
            _ => {}
        });
    }
}

/// What production code reads from anywhere in the file: `include!("..")`, and a module with a path declared inside
/// a function.
fn elsewhere(file: &SourceFile, root: Node, place: &Place, found: &mut Found) {
    walk(root, |node| {
        let read = match node.kind() {
            "identifier" if file.text_of(node) == "include" => included(file, node).into_iter().collect(),
            "mod_item" if node.parent().is_some_and(|holder| holder.kind() == "block") => {
                written::paths(&crate::rust::attributes(file, node)).0
            }
            _ => return,
        };
        if !read.is_empty() && !in_test(file, node) {
            found
                .production
                .extend(read.iter().map(|path| module_of(&place.beside.join(path))));
        }
    });
}

fn included(file: &SourceFile, name: Node) -> Option<String> {
    let path = name
        .parent()
        .filter(|path| path.kind() == "scoped_identifier")
        .unwrap_or(name);
    let mark = path.next_sibling().filter(|mark| mark.kind() == "!")?;
    let given = named_children(mark.next_sibling()?)
        .into_iter()
        .find(|given| !given.kind().ends_with("_comment"));
    let literal = given.filter(|given| matches!(given.kind(), "string_literal" | "raw_string_literal"))?;
    written::string(file.text_of(literal))
}

fn in_test(file: &SourceFile, node: Node) -> bool {
    std::iter::successors(Some(node), Node::parent).any(|at| {
        let holds_items = matches!(at.kind(), "declaration_list" | "block");
        crate::rust::is_test(&crate::rust::attributes(file, at))
            || holds_items && crate::rust::structure::inner_test(file, at)
    })
}
