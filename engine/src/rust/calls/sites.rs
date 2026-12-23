use super::declared::Table;
use super::{Unit, macros, uses, values};
use crate::context::calls::{Call, LibraryCall};
use crate::engine::source::{ParentTable, SourceFile, parent, walk};
use crate::rust::crates::Model;
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Default)]
pub struct Found {
    pub calls: Vec<(usize, Call)>,
    pub refused: Vec<(usize, &'static str)>,
    pub library: Vec<LibraryCall>,
    asked: HashSet<(String, &'static str)>,
}

pub struct Site<'a> {
    pub unit: &'a Unit,
    pub file: &'a SourceFile,
    pub model: Model<'a>,
    pub table: &'a Table,
    crate_name: Option<&'a str>,
}

impl Site<'_> {
    pub fn refuse(&self, found: &mut Found, name: &str, reason: &'static str) {
        let named = self.table.named(name);
        if !named.is_empty() && found.asked.insert((name.to_string(), reason)) {
            found.refused.extend(named.iter().map(|at| (*at, reason)));
        }
    }

    pub fn tested(&self, node: Node) -> bool {
        let mut current = Some(node);
        while let Some(at) = current {
            if at.kind().ends_with("_item") && crate::rust::is_test(&crate::rust::attributes(self.file, at)) {
                return true;
            }
            current = parent(at);
        }
        self.unit.test
    }

    pub fn caller(&self, node: Node) -> String {
        let mut current = parent(node);
        while let Some(at) = current {
            if at.kind() == "function_item" {
                let name = at.child_by_field_name("name");
                return name.map_or_else(String::new, |it| self.file.text_of(it).to_string());
            }
            current = parent(at);
        }
        String::new()
    }

    pub fn record(&self, node: Node, line: usize, args: Vec<crate::context::calls::Argument>) -> Call {
        let (uses, awaited) = uses::of(self, node);
        Call {
            file: self.unit.relative.clone(),
            line,
            caller: self.caller(node),
            test: self.tested(node),
            args,
            uses,
            catch: None,
            awaited,
        }
    }
}

fn within(node: Node, kinds: &[&str]) -> bool {
    let mut current = parent(node);
    while let Some(at) = current {
        if kinds.contains(&at.kind()) {
            return true;
        }
        current = parent(at);
    }
    false
}

fn binds(node: Node) -> bool {
    let mut current = node;
    while let Some(above) = parent(current) {
        let pattern = above.child_by_field_name("pattern").is_some_and(|it| it.id() == current.id());
        match above.kind() {
            "let_declaration" | "parameter" | "for_expression" | "let_condition" => return pattern,
            "closure_parameters" | "match_pattern" => return true,
            kind if kind.ends_with("_pattern") => current = above,
            _ => return false,
        }
    }
    false
}

pub fn callee(path: Node) -> Option<Node> {
    let mut current = path;
    let mut above = parent(current)?;
    if above.kind() == "generic_function" {
        (current, above) = (above, parent(above)?);
    }
    let called = above.kind() == "call_expression"
        && above.child_by_field_name("function").is_some_and(|it| it.id() == current.id());
    called.then_some(above)
}

const PRIMITIVES: &[&str] = &[
    "bool", "char", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "str", "u128", "u16", "u32", "u64", "u8",
    "usize",
];

fn names_something_else(path: Node, written: &str) -> bool {
    let primitive = written.split_once("::").is_some_and(|(first, _)| PRIMITIVES.contains(&first));
    primitive
        || parent(path).is_some_and(|above| {
            let holds = |field| above.child_by_field_name(field).is_some_and(|it| it.id() == path.id());
            match above.kind() {
                "macro_invocation" => holds("macro"),
                "scoped_identifier" | "scoped_type_identifier" | "scoped_use_list" => holds("path"),
                _ => false,
            }
        })
}

fn outside(site: &Site, written: &str) -> bool {
    let Some((first, _)) = written.trim_start_matches("::").split_once("::") else { return false };
    matches!(first, "std" | "core" | "alloc") || site.model.dependency(first).is_some_and(|found| found.path.is_none())
}

fn resolve(site: &Site, node: Node, written: &str) -> Option<String> {
    let found = site.model.resolve_type(node, written)?;
    let Some((first, rest)) = written.split_once("::") else { return Some(found) };
    if !site.table.at(&found).is_empty() || !site.table.names.contains(first) {
        return Some(found);
    }
    let holders = std::iter::successors(parent(node), |at| parent(*at));
    let holders = holders.filter(|at| matches!(at.kind(), "source_file" | "declaration_list" | "block"));
    for holder in holders {
        if let Some(path) = crate::rust::crates::imports(site.file, holder).get(first) {
            return site.model.resolve_type(node, &format!("{}::{rest}", path.join("::")));
        }
    }
    Some(found)
}

fn mention(site: &Site, node: Node, found: &mut Found) {
    let name = site.file.text_of(node);
    let name = name.strip_prefix("r#").unwrap_or(name);
    if !site.table.names.contains(name) {
        return;
    }
    let above = parent(node);
    let mut path = node;
    if let Some(above) = above.filter(|above| above.kind() == "scoped_identifier") {
        if above.child_by_field_name("name").is_none_or(|it| it.id() != node.id()) {
            return;
        }
        path = above;
    } else if above.is_some_and(|above| above.child_by_field_name("name").is_some_and(|it| it.id() == node.id())) {
        return;
    }
    if binds(path) || within(path, &["use_declaration", "attribute_item"]) {
        return;
    }
    let written = site.file.text_of(path);
    if written.starts_with("Self::") || written.starts_with('<') {
        return;
    }
    if names_something_else(path, written) {
        return;
    }
    if path.kind() == "identifier" && values::visible(site.file, path, name) {
        return;
    }
    let call = callee(path);
    match resolve(site, path, written) {
        Some(resolved) => {
            for at in site.table.at(&resolved) {
                match call.and_then(|call| Some((call, call.child_by_field_name("arguments")?))) {
                    Some((call, arguments)) => {
                        let args = values::arguments(site, arguments);
                        found.calls.push((*at, site.record(call, path.start_position().row + 1, args)));
                    }
                    None => found.refused.push((*at, "used as a value")),
                }
            }
        }
        None if outside(site, written) => {}
        None => site.refuse(found, name, "a use of it does not resolve"),
    }
}

fn library(site: &Site, call: Node, found: &mut Found) {
    let Some(function) = call.child_by_field_name("function") else { return };
    let function = match function.kind() {
        "generic_function" => function.child_by_field_name("function").unwrap_or(function),
        _ => function,
    };
    let Some(arguments) = call.child_by_field_name("arguments") else { return };
    if !matches!(function.kind(), "identifier" | "scoped_identifier") {
        return;
    }
    let Some(resolved) = site.model.resolve(function) else { return };
    let Some((package, member)) = resolved.split_once("::") else { return };
    if Some(package) == site.crate_name || !site.table.at(&resolved).is_empty() {
        return;
    }
    let constructs = member.rsplit("::").next().is_some_and(|last| last.starts_with(char::is_uppercase));
    let args = values::arguments(site, arguments);
    let call = site.record(call, function.start_position().row + 1, args);
    found.library.push(LibraryCall { package: package.to_string(), member: member.to_string(), constructs, call });
}

fn string(site: &Site, node: Node, found: &mut Found) {
    let value = site.file.text_of(node).trim_start_matches('r').trim_matches('#').trim_matches('"');
    let name = value.rsplit("::").next().unwrap_or_default();
    site.refuse(found, name, "named in a string");
}

pub fn of(unit: &Unit, file: &SourceFile, table: &Table) -> Found {
    let _parents = ParentTable::of(file.tree.root_node());
    let crate_name = unit.module.as_deref().and_then(|module| module.split("::").next());
    let site = Site { unit, file, model: Model::of(file), table, crate_name };
    let mut found = Found::default();
    let mut seen = HashSet::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "identifier" if !within(node, &["token_tree"]) => mention(&site, node, &mut found),
        "call_expression" => library(&site, node, &mut found),
        "string_literal" | "raw_string_literal" if within(node, &["attribute_item"]) => {
            string(&site, node, &mut found);
        }
        "token_tree" if !within(node, &["token_tree"]) && seen.insert(node.id()) => {
            macros::of(&site, node, &mut found);
        }
        _ => {}
    });
    found
}
