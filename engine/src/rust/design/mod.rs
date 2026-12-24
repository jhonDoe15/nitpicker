//! The design facts of Rust sources in the shape the shared design rules read: the enums of the run as types and,
//! per function, the arms of each `match` and `matches!` that treat several variants of one of them alike. A
//! decision is written down only when every variant of the arm resolves to the same enum of the run; an arm with a
//! guard or a pattern that looks into a variant says nothing about the variants alone and is left out, and so is an
//! arm that does nothing or only panics, which decides nothing about them. A name two declarations share (two
//! crate roots of one package, two `cfg` twins) names neither of them, and so does a name a block declares anew.
mod patterns;
#[cfg(test)]
mod tests;

use crate::engine::source::{SourceFile, ancestor, named_children, parent, walk};
use crate::engine::{self, Language};
use crate::rust::context::Listed;
use crate::rust::crates::Model;
use crate::rust::structure::inner_test;
use crate::rust::test_modules::TestModules;
use crate::rust::{Rust, attributes, is_test};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use tree_sitter::Node;

const PASS: &str = "design";
const PANICS: &[&str] = &["panic", "unreachable", "unimplemented", "todo"];

#[derive(Serialize)]
pub struct Type {
    id: String,
    file: String,
    name: String,
    line: usize,
    kind: &'static str,
    exported: bool,
    cases: Vec<String>,
}

#[derive(Serialize)]
pub struct Callable {
    id: String,
    file: String,
    name: String,
    line: usize,
    kind: &'static str,
    exported: bool,
    decisions: Vec<Decision>,
}

#[derive(Serialize)]
struct Decision {
    subject: String,
    groups: Vec<Vec<String>>,
    line: usize,
}

#[derive(Serialize, Default)]
pub struct Design {
    types: Vec<Type>,
    callables: Vec<Callable>,
}

pub fn facts(files: &[Listed]) -> Design {
    let paths: Vec<_> = files.iter().map(|listed| listed.path.clone()).collect();
    let tests = TestModules::of(&paths);
    let read: Vec<Design> = files.par_iter().filter(|listed| !tests.holds(Path::new(&listed.path))).filter_map(read).collect();
    let mut design = Design::default();
    for found in read {
        design.types.extend(found.types);
        design.callables.extend(found.callables);
    }
    keep_known(&mut design);
    design
}

fn read(listed: &Listed) -> Option<Design> {
    let file = engine::runner::parse(&listed.path, &Rust)?;
    if !engine::guard::within_limit(&file.tree) || Rust.broken(&file) {
        return None;
    }
    engine::guard::file(PASS, &listed.shown, || {
        let mut reader = Reader { file: &file, shown: &listed.shown, model: Model::of(&file), found: Design::default() };
        let root = file.tree.root_node();
        if !inner_test(&file, root) {
            reader.items(root, "");
        }
        reader.found
    })
    .ok()
}

/// Drops the decisions over what is not an enum of the run, and over names that are not its variants.
fn keep_known(design: &mut Design) {
    let mut declared: HashMap<String, usize> = HashMap::new();
    for found in &design.types {
        *declared.entry(found.id.clone()).or_default() += 1;
    }
    design.types.retain(|found| declared[&found.id] == 1);
    let cases: HashMap<&str, &[String]> = design.types.iter().map(|found| (found.id.as_str(), found.cases.as_slice())).collect();
    for callable in &mut design.callables {
        callable.decisions.retain(|decision| {
            cases.get(decision.subject.as_str()).is_some_and(|known| decision.groups.iter().flatten().all(|variant| known.contains(variant)))
        });
    }
    design.callables.retain(|callable| !callable.decisions.is_empty());
}

struct Reader<'f> {
    file: &'f SourceFile,
    shown: &'f str,
    model: Model<'f>,
    found: Design,
}

impl<'f> Reader<'f> {
    fn items(&mut self, holder: Node<'f>, owner: &str) {
        for item in named_children(holder) {
            if is_test(&attributes(self.file, item)) {
                continue;
            }
            let name = item.child_by_field_name("name").map_or("", |name| self.file.text_of(name));
            let body = item.child_by_field_name("body");
            match item.kind() {
                "enum_item" => self.enumeration(item),
                "function_item" => self.function(item, owner),
                "mod_item" => {
                    if let Some(body) = body.filter(|body| !inner_test(self.file, *body)) {
                        self.items(body, "");
                    }
                }
                "trait_item" => {
                    if let Some(body) = body {
                        self.items(body, name);
                    }
                }
                "impl_item" => {
                    if let (Some(body), Some(kind)) = (body, item.child_by_field_name("type")) {
                        let written = self.file.text_of(kind);
                        self.items(body, written.split('<').next().unwrap_or(written));
                    }
                }
                _ => {}
            }
        }
    }

    fn enumeration(&mut self, item: Node<'f>) {
        let (Some(name), Some(body)) = (item.child_by_field_name("name"), item.child_by_field_name("body")) else { return };
        let Some(id) = self.model.resolve_type(name, self.file.text_of(name)) else { return };
        let cases = named_children(body)
            .into_iter()
            .filter(|variant| variant.kind() == "enum_variant")
            .filter_map(|variant| variant.child_by_field_name("name"))
            .map(|variant| self.file.text_of(variant).to_string())
            .collect();
        let exported = named_children(item).iter().any(|child| child.kind() == "visibility_modifier" && self.file.text_of(*child) == "pub");
        self.found.types.push(Type {
            id,
            file: self.shown.to_string(),
            name: self.file.text_of(name).to_string(),
            line: item.start_position().row + 1,
            kind: "enum",
            exported,
            cases,
        });
    }

    fn function(&mut self, item: Node<'f>, owner: &str) {
        let (Some(name), Some(body)) = (item.child_by_field_name("name"), item.child_by_field_name("body")) else { return };
        let mut decisions = Vec::new();
        walk(body, |node| match node.kind() {
            "match_expression" if !self.test_only(node) => self.matched(node, &mut decisions),
            "macro_invocation" if !self.test_only(node) => self.asked(node, &mut decisions),
            _ => {}
        });
        if decisions.is_empty() {
            return;
        }
        let name = self.file.text_of(name);
        let line = item.start_position().row + 1;
        self.found.callables.push(Callable {
            id: format!("{}#{line}:{}", self.shown, item.start_byte()),
            file: self.shown.to_string(),
            name: if owner.is_empty() { name.to_string() } else { format!("{owner}::{name}") },
            line,
            kind: "function",
            exported: false,
            decisions,
        });
    }

    fn matched(&self, node: Node<'f>, decisions: &mut Vec<Decision>) {
        let Some(body) = node.child_by_field_name("body") else { return };
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for arm in named_children(body).into_iter().filter(|arm| arm.kind() == "match_arm") {
            if self.test_only(arm) || arm.child_by_field_name("value").is_none_or(|value| self.idle(value)) {
                continue;
            }
            let Some(pattern) = arm.child_by_field_name("pattern").filter(|pattern| pattern.child_by_field_name("condition").is_none()) else { continue };
            let Some(pattern) = named_children(pattern).into_iter().next() else { continue };
            groups.extend(patterns::alternatives(&self.file.text, pattern).and_then(|found| self.group(node, found)));
        }
        record(node, groups, decisions);
    }

    /// Whether an attribute on the node, or on anything around it inside its function, keeps it to test builds.
    fn test_only(&self, node: Node<'f>) -> bool {
        std::iter::successors(Some(node), |inner| parent(*inner))
            .take_while(|inner| inner.kind() != "function_item")
            .any(|inner| {
                let own: Vec<&str> = named_children(inner).into_iter().filter(|child| child.kind() == "attribute_item").map(|child| self.file.text_of(child)).collect();
                is_test(&attributes(self.file, inner)) || (inner.kind() == "match_arm" && is_test(&own))
            })
    }

    /// Whether a block around the node declares `name` itself, which the path of its module does not tell apart.
    fn declared_in_block(&self, at: Node<'f>, name: &str) -> bool {
        std::iter::successors(Some(at), |inner| parent(*inner))
            .filter(|inner| inner.kind() == "block")
            .flat_map(named_children)
            .any(|item| item.child_by_field_name("name").is_some_and(|found| self.file.text_of(found) == name))
    }

    /// `()`, `{}` or a panic.
    fn idle(&self, value: Node<'f>) -> bool {
        let inside = named_children(value).into_iter().filter(|child| !child.kind().ends_with("comment")).collect::<Vec<_>>();
        match value.kind() {
            "unit_expression" => true,
            "block" => match inside.as_slice() {
                [] => true,
                [only] => self.idle(only.named_child(0).filter(|_| only.kind() == "expression_statement").unwrap_or(*only)),
                _ => false,
            },
            "macro_invocation" => value.child_by_field_name("macro").is_some_and(|name| PANICS.contains(&self.file.text_of(name).rsplit("::").next().unwrap_or_default().trim())),
            _ => false,
        }
    }

    fn asked(&self, node: Node<'f>, decisions: &mut Vec<Decision>) {
        let named = node.child_by_field_name("macro").map(|name| self.file.text_of(name));
        if !matches!(named, Some("matches" | "std::matches" | "core::matches")) {
            return;
        }
        let Some(tokens) = named_children(node).into_iter().find(|child| child.kind() == "token_tree") else { return };
        let found = patterns::of_matches(self.file.text_of(tokens)).and_then(|found| self.group(node, found));
        record(node, found.into_iter().collect(), decisions);
    }

    /// The enum every alternative names, with the variants.
    fn group(&self, at: Node<'f>, alternatives: Vec<String>) -> Option<(String, Vec<String>)> {
        let mut subject = None;
        let mut variants = Vec::new();
        for written in alternatives {
            let (holder, variant) = written.rsplit_once("::")?;
            let holder = if holder == "Self" { self.file.text_of(ancestor(at, &["impl_item"])?.child_by_field_name("type")?) } else { holder };
            if self.declared_in_block(at, holder.split("::").next().unwrap_or(holder)) {
                return None;
            }
            let found = self.model.resolve_type(at, holder)?;
            if subject.get_or_insert_with(|| found.clone()) != &found {
                return None;
            }
            variants.push(variant.to_string());
        }
        variants.sort();
        variants.dedup();
        Some((subject?, variants)).filter(|(_, variants)| variants.len() > 1)
    }
}

fn record(node: Node, groups: Vec<(String, Vec<String>)>, decisions: &mut Vec<Decision>) {
    let line = node.start_position().row + 1;
    let first = decisions.len();
    for (subject, group) in groups {
        match decisions[first..].iter_mut().find(|decision| decision.subject == subject) {
            Some(decision) => decision.groups.push(group),
            None => decisions.push(Decision { subject, groups: vec![group], line }),
        }
    }
}
