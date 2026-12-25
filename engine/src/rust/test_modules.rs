use crate::engine::source::{SourceFile, named_children};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tree_sitter::Node;

#[derive(Default)]
pub struct TestModules(Vec<PathBuf>);

impl TestModules {
    pub fn of(paths: &[PathBuf]) -> TestModules {
        let mut found = Found::default();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            let Some(beside) = path.parent() else { continue };
            if !text.contains("mod") {
                continue;
            }
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
            let below = if matches!(stem, "mod" | "lib" | "main") { beside.to_path_buf() } else { beside.join(stem) };
            declared(&text, &Place { beside: beside.to_path_buf(), below, test: false }, &mut found);
        }
        TestModules(found.test.into_iter().filter(|module| !found.other.contains(module)).collect())
    }

    pub fn holds(&self, path: &Path) -> bool {
        self.0.iter().any(|module| path.with_extension("") == *module || path.starts_with(module))
    }
}

#[derive(Default)]
struct Found {
    test: Vec<PathBuf>,
    other: std::collections::HashSet<PathBuf>,
}

impl Found {
    fn add(&mut self, module: PathBuf, test: bool) {
        if test {
            self.test.push(module);
        } else {
            self.other.insert(module);
        }
    }
}

#[derive(Clone)]
struct Place {
    beside: PathBuf,
    below: PathBuf,
    test: bool,
}

fn declared(text: &str, place: &Place, found: &mut Found) {
    let Some(tree) = crate::engine::runner::parse_text(text, &super::Rust) else { return };
    if !crate::engine::guard::within_limit(&tree) {
        return;
    }
    let file = SourceFile { path: String::new(), text: text.to_string(), tree, names: Default::default(), lone_returns: Vec::new(), above: Default::default(), patterns: Default::default() };
    let root = file.tree.root_node();
    let test = place.test || super::structure::inner_test(&file, root);
    items(&file, root, &Place { test, ..place.clone() }, found);
}

fn items(file: &SourceFile, holder: Node, place: &Place, found: &mut Found) {
    for item in named_children(holder) {
        let attributes = super::attributes(file, item);
        let test = place.test || super::is_test(&attributes);
        match item.kind() {
            "mod_item" => module(file, item, &attributes, &Place { test, ..place.clone() }, found),
            "macro_invocation" | "macro_definition" => scanned(file.text_of(item), &Place { test, ..place.clone() }, found),
            "expression_statement" => {
                for call in named_children(item).into_iter().filter(|child| child.kind() == "macro_invocation") {
                    scanned(file.text_of(call), &Place { test, ..place.clone() }, found);
                }
            }
            _ => {}
        }
    }
}

fn module(file: &SourceFile, item: Node, attributes: &[&str], place: &Place, found: &mut Found) {
    let Some(name) = item.child_by_field_name("name") else { return };
    let name = file.text_of(name).trim_start_matches("r#");
    let written = attributes.iter().find_map(|attribute| path_of(attribute));
    let Some(body) = item.child_by_field_name("body") else {
        let module = match written {
            Some(written) => place.beside.join(written).with_extension(""),
            None => place.below.join(name),
        };
        found.add(module, place.test);
        return;
    };
    let folder = written.map_or_else(|| place.below.join(name), |written| place.beside.join(written));
    let test = place.test || super::structure::inner_test(file, body);
    items(file, body, &Place { beside: folder.clone(), below: folder, test }, found);
}

fn scanned(text: &str, place: &Place, found: &mut Found) {
    static DECLARED: LazyLock<Regex> = LazyLock::new(|| {
        let before = r"((?:(?:#\[(?:[^\[\]]|\[[^\[\]]*\])*\]|//[^\n]*)\s*)*)";
        Regex::new(&format!(r"{before}(?:pub(?:\s*\([^)]*\))?\s+)?\bmod\s+(?:r#)?(\w+)\s*;")).expect("regex")
    });
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)#\[(?:[^\[\]]|\[[^\[\]]*\])*\]|//[^\n]*").expect("regex"));
    for declaration in DECLARED.captures_iter(text) {
        let attributes: Vec<&str> = ATTRIBUTE.find_iter(&declaration[1]).map(|found| found.as_str()).filter(|found| found.starts_with('#')).collect();
        let written = attributes.iter().find_map(|attribute| path_of(attribute));
        let module = written.map_or_else(|| place.below.join(&declaration[2]), |written| place.beside.join(written).with_extension(""));
        found.add(module, place.test || super::is_test(&attributes));
    }
}

fn path_of(attribute: &str) -> Option<&str> {
    let inner = attribute.strip_prefix("#[")?.strip_suffix(']')?.trim();
    let value = inner.strip_prefix("path")?.trim_start().strip_prefix('=')?.trim();
    value.strip_prefix('"')?.strip_suffix('"')
}
