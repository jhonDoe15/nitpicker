//! The design facts of Rust sources in the shape the shared design rules read: the enums of the run as types and,
//! per function, the arms of each `match` and `matches!` that treat several variants of one of them alike. A
//! decision is written down only when every variant of the arm resolves to the same enum of the run; an arm with a
//! guard or a pattern that looks into a variant says nothing about the variants alone and is left out, and so is an
//! arm that does nothing or only panics, which decides nothing about them. A name two declarations share (two
//! crate roots of one package, two `cfg` twins) names neither of them, and so does a name a block declares anew.
mod patterns;
mod steps;
#[cfg(test)]
mod tests;

use crate::engine::source::{SourceFile, ancestor, named_children, parent, walk};
use crate::rust::context::Listed;
use crate::rust::crates::Model;
use crate::rust::structure::inner_test;
use crate::rust::test_modules::TestModules;
use crate::rust::typed::{self, Opened, Project};
use crate::rust::{attributes, is_test, repeats};
use serde::Serialize;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    calls: Vec<steps::Call>,
    decisions: Vec<Decision>,
}

#[derive(Serialize)]
struct Decision {
    subject: String,
    groups: Vec<Vec<String>>,
    line: usize,
    /// Whether it is a `match` that does more than answer yes or no.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    selects: bool,
}

#[derive(Serialize, Default)]
pub struct Design {
    types: Vec<Type>,
    callables: Vec<Callable>,
}

pub fn facts(files: &[Listed], tests: &TestModules) -> (Design, Vec<Value>) {
    let first = typed::each(files, tests, |opened| {
        if !opened.written {
            return (Design::default(), None);
        }
        (decided(opened), Some(typed::declared::of(opened)))
    });
    let (mut design, mut declared) = (Design::default(), Vec::new());
    for (found, of_file) in first {
        design.types.extend(found.types);
        design.callables.extend(found.callables);
        declared.extend(of_file);
    }
    keep_known(&mut design);
    let project = Project::of(declared);
    let second = typed::each(files, tests, |opened| {
        let read = || (steps::read(opened, &project), repeats::sites(opened, &project));
        opened.written.then(read)
    });
    let (stepped, sites): (Vec<Design>, Vec<_>) = second.into_iter().flatten().unzip();
    steps::add(&mut design, stepped);
    (design, repeats::rows(sites.into_iter().flatten().collect(), &project))
}

fn decided(opened: &Opened) -> Design {
    let Opened { file, shown, model, .. } = opened;
    let mut reader = Reader {
        file,
        shown,
        model,
        declared: RefCell::default(),
        found: Design::default(),
    };
    reader.items(file.tree.root_node());
    reader.found
}

/// Drops the decisions over what is not an enum of the run, and over names that are not its variants.
fn keep_known(design: &mut Design) {
    let mut declared: HashMap<String, usize> = HashMap::new();
    for found in &design.types {
        *declared.entry(found.id.clone()).or_default() += 1;
    }
    design.types.retain(|found| declared[&found.id] == 1);
    let cases: HashMap<&str, &[String]> = design
        .types
        .iter()
        .map(|found| (found.id.as_str(), found.cases.as_slice()))
        .collect();
    for callable in &mut design.callables {
        callable.decisions.retain(|decision| {
            cases
                .get(decision.subject.as_str())
                .is_some_and(|known| decision.groups.iter().flatten().all(|variant| known.contains(variant)))
        });
    }
    design.callables.retain(|callable| !callable.decisions.is_empty());
}

struct Reader<'r, 'f> {
    file: &'f SourceFile,
    shown: &'r str,
    model: &'r Model<'f>,
    /// The names the items of each block asked about declare.
    declared: RefCell<HashMap<usize, HashSet<&'f str>>>,
    found: Design,
}

impl<'f> Reader<'_, 'f> {
    fn items(&mut self, holder: Node<'f>) {
        for item in named_children(holder) {
            if is_test(&attributes(self.file, item)) {
                continue;
            }
            let body = item.child_by_field_name("body");
            match item.kind() {
                "enum_item" => self.enumeration(item),
                "function_item" => self.function(item),
                "mod_item" => {
                    if let Some(body) = body.filter(|body| !inner_test(self.file, *body)) {
                        self.items(body);
                    }
                }
                "trait_item" | "impl_item" => {
                    if let Some(body) = body {
                        self.items(body);
                    }
                }
                _ => {}
            }
        }
    }

    fn enumeration(&mut self, item: Node<'f>) {
        let (Some(name), Some(body)) = (item.child_by_field_name("name"), item.child_by_field_name("body")) else {
            return;
        };
        let Some(id) = self.model.resolve_type(name, self.file.text_of(name)) else {
            return;
        };
        let cases = named_children(body)
            .into_iter()
            .filter(|variant| variant.kind() == "enum_variant")
            .filter_map(|variant| variant.child_by_field_name("name"))
            .map(|variant| self.file.text_of(variant).to_string())
            .collect();
        let exported = named_children(item)
            .iter()
            .any(|child| child.kind() == "visibility_modifier" && self.file.text_of(*child) == "pub");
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

    fn function(&mut self, item: Node<'f>) {
        let Some(body) = item.child_by_field_name("body") else {
            return;
        };
        let mut decisions = Vec::new();
        walk(body, |node| match node.kind() {
            "match_expression" if !self.test_only(node) => self.matched(node, &mut decisions),
            "macro_invocation" if !self.test_only(node) => self.asked(node, &mut decisions),
            _ => {}
        });
        if decisions.is_empty() {
            return;
        }
        if let Some(callable) = callable(self.file, self.shown, item) {
            self.found.callables.push(Callable { decisions, ..callable });
        }
    }

    fn matched(&self, node: Node<'f>, decisions: &mut Vec<Decision>) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        let mut selects = false;
        for arm in named_children(body).into_iter().filter(|arm| arm.kind() == "match_arm") {
            let Some(value) = arm
                .child_by_field_name("value")
                .filter(|value| !self.test_only(arm) && !self.idle(*value))
            else {
                continue;
            };
            selects |= !patterns::is_yes_or_no(value);
            let Some(pattern) = arm
                .child_by_field_name("pattern")
                .filter(|pattern| pattern.child_by_field_name("condition").is_none())
            else {
                continue;
            };
            let Some(pattern) = named_children(pattern).into_iter().next() else {
                continue;
            };
            groups.extend(patterns::alternatives(&self.file.text, pattern).and_then(|found| self.group(node, found)));
        }
        record(node, groups, selects, decisions);
    }

    /// Whether an attribute on the node, or on anything around it inside its function, keeps it to test builds.
    fn test_only(&self, node: Node<'f>) -> bool {
        std::iter::successors(Some(node), |inner| parent(*inner))
            .take_while(|inner| inner.kind() != "function_item")
            .any(|inner| {
                is_test(&attributes(self.file, inner))
                    || (inner.kind() == "match_arm" && is_test(&self.arm_attributes(inner)))
            })
    }

    /// The attributes a match arm holds as its own children.
    fn arm_attributes(&self, arm: Node<'f>) -> Vec<&'f str> {
        named_children(arm)
            .into_iter()
            .filter(|child| child.kind() == "attribute_item")
            .map(|child| self.file.text_of(child))
            .collect()
    }

    /// Whether a block around the node declares `name` itself, which the path of its module does not tell apart.
    fn declared_in_block(&self, at: Node<'f>, name: &str) -> bool {
        std::iter::successors(Some(at), |inner| parent(*inner))
            .filter(|inner| inner.kind() == "block")
            .any(|block| {
                let mut declared = self.declared.borrow_mut();
                let names = declared.entry(block.id()).or_insert_with(|| {
                    named_children(block)
                        .into_iter()
                        .filter_map(|item| item.child_by_field_name("name"))
                        .map(|found| self.file.text_of(found))
                        .collect()
                });
                names.contains(name)
            })
    }

    /// `()`, `{}` or a panic.
    fn idle(&self, value: Node<'f>) -> bool {
        let inside = named_children(value)
            .into_iter()
            .filter(|child| !child.kind().ends_with("comment"))
            .collect::<Vec<_>>();
        match value.kind() {
            "unit_expression" => true,
            "block" => match inside.as_slice() {
                [] => true,
                [only] => self.idle(
                    only.named_child(0)
                        .filter(|_| only.kind() == "expression_statement")
                        .unwrap_or(*only),
                ),
                _ => false,
            },
            "macro_invocation" => value.child_by_field_name("macro").is_some_and(|name| {
                PANICS.contains(&self.file.text_of(name).rsplit("::").next().unwrap_or_default().trim())
            }),
            _ => false,
        }
    }

    fn asked(&self, node: Node<'f>, decisions: &mut Vec<Decision>) {
        let named = node.child_by_field_name("macro").map(|name| self.file.text_of(name));
        if !matches!(named, Some("matches" | "std::matches" | "core::matches")) {
            return;
        }
        let Some(tokens) = named_children(node)
            .into_iter()
            .find(|child| child.kind() == "token_tree")
        else {
            return;
        };
        let found = patterns::of_matches(self.file.text_of(tokens)).and_then(|found| self.group(node, found));
        record(node, found.into_iter().collect(), false, decisions);
    }

    /// The enum every alternative names, with the variants.
    fn group(&self, at: Node<'f>, alternatives: Vec<String>) -> Option<(String, Vec<String>)> {
        let mut subject = None;
        let mut variants = Vec::new();
        for written in alternatives {
            let (holder, variant) = written.rsplit_once("::")?;
            let holder = if holder == "Self" {
                self.file
                    .text_of(ancestor(at, &["impl_item"])?.child_by_field_name("type")?)
            } else {
                holder
            };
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

fn callable(file: &SourceFile, shown: &str, item: Node) -> Option<Callable> {
    let name = file.text_of(item.child_by_field_name("name")?);
    let line = file.line(item);
    let holder = parent(item).and_then(parent);
    let kind = holder.and_then(|holder| match holder.kind() {
        "impl_item" => holder.child_by_field_name("type"),
        "trait_item" => holder.child_by_field_name("name"),
        _ => None,
    });
    let owner = kind.and_then(|kind| file.text_of(kind).split('<').next());
    Some(Callable {
        id: format!("{shown}#{line}:{}", item.start_byte()),
        file: shown.to_string(),
        name: owner.map_or(name.to_string(), |owner| format!("{owner}::{name}")),
        line,
        kind: "function",
        exported: false,
        owner: None,
        calls: Vec::new(),
        decisions: Vec::new(),
    })
}

fn record(node: Node, groups: Vec<(String, Vec<String>)>, selects: bool, decisions: &mut Vec<Decision>) {
    let line = node.start_position().row + 1;
    let first = decisions.len();
    for (subject, group) in groups {
        match decisions[first..]
            .iter_mut()
            .find(|decision| decision.subject == subject)
        {
            Some(decision) => decision.groups.push(group),
            None => decisions.push(Decision {
                subject,
                groups: vec![group],
                line,
                selects,
            }),
        }
    }
}
