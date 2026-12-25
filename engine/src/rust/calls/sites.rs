use super::declared::Table;
use super::{Unit, macros, uses, values};
use crate::context::calls::{Call, LibraryCall};
use crate::engine::source::{ParentTable, SourceFile, ancestor, parent, walk};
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
            apart: false,
        }
    }
}

pub fn binds(node: Node) -> bool {
    let mut current = node;
    while let Some(above) = parent(current) {
        let pattern = above
            .child_by_field_name("pattern")
            .is_some_and(|it| it.id() == current.id());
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
        && above
            .child_by_field_name("function")
            .is_some_and(|it| it.id() == current.id());
    called.then_some(above)
}

pub(crate) const PRIMITIVES: &[&str] = &[
    "bool", "char", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "str", "u128", "u16", "u32", "u64", "u8",
    "usize",
];

fn names_something_else(path: Node) -> bool {
    parent(path).is_some_and(|above| {
        let holds = |field| above.child_by_field_name(field).is_some_and(|it| it.id() == path.id());
        match above.kind() {
            "macro_invocation" => holds("macro"),
            "scoped_identifier" | "scoped_type_identifier" | "scoped_use_list" => holds("path"),
            _ => false,
        }
    })
}

fn outside(site: &Site, path: &str) -> bool {
    let Some((first, _)) = path.split_once("::") else {
        return false;
    };
    matches!(first, "std" | "core" | "alloc") || site.model.dependency(first).is_some_and(|found| found.path.is_none())
}

pub enum Reached {
    Functions(Vec<usize>),
    Elsewhere,
    Unknown,
}

pub fn reached(site: &Site, scope: Node, written: &str) -> Reached {
    let resolved = resolve(site, scope, written);
    let found = resolved
        .as_deref()
        .map(|path| site.table.at(path, root(site, scope, written)))
        .unwrap_or_default();
    if !found.is_empty() {
        return Reached::Functions(found);
    }
    let path = resolved.as_deref().unwrap_or(written).trim_start_matches("::");
    let qualifier = path.rsplit("::").nth(1);
    let typed = qualifier.is_some_and(|it| it.starts_with(char::is_uppercase) || it.starts_with('<'));
    let primitive = written
        .split_once("::")
        .is_some_and(|(first, _)| PRIMITIVES.contains(&first));
    if typed || primitive || outside(site, path) {
        Reached::Elsewhere
    } else {
        Reached::Unknown
    }
}

fn resolve(site: &Site, node: Node, written: &str) -> Option<String> {
    let found = site.model.resolve_type(node, written)?;
    let Some((first, rest)) = written.split_once("::") else {
        return Some(found);
    };
    let hit = !site.table.at(&found, site.unit.root.as_deref()).is_empty();
    if hit || !site.table.names.contains(first) {
        return Some(found);
    }
    match imported(site, node, first) {
        Some(path) => site.model.resolve_type(node, &format!("{}::{rest}", path.join("::"))),
        None => Some(found),
    }
}

fn imported(site: &Site, node: Node, name: &str) -> Option<Vec<String>> {
    let holders = std::iter::successors(parent(node), |at| parent(*at));
    let mut holders = holders.filter(|at| matches!(at.kind(), "source_file" | "declaration_list" | "block"));
    holders.find_map(|holder| crate::rust::crates::imports(site.file, holder).remove(name))
}

fn root<'a>(site: &'a Site, node: Node, written: &str) -> Option<&'a str> {
    let own = site.unit.root.as_deref()?;
    let head = written.trim_start_matches("::").split("::").next().unwrap_or_default();
    let library = site.crate_name.is_some_and(|name| {
        head == name || imported(site, node, head).is_some_and(|path| path.first().is_some_and(|it| it == name))
    });
    (!library).then_some(own)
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
    if binds(path) || ancestor(path, &["use_declaration", "attribute_item"]).is_some() {
        return;
    }
    let written = site.file.text_of(path);
    if written.starts_with("Self::") || written.starts_with('<') {
        return;
    }
    if names_something_else(path) {
        return;
    }
    if path.kind() == "identifier" && values::visible(site.file, path, name) {
        return;
    }
    let call = callee(path);
    match reached(site, path, written) {
        Reached::Functions(functions) => {
            for at in functions {
                match call.and_then(|call| Some((call, call.child_by_field_name("arguments")?))) {
                    Some((call, arguments)) => {
                        let args = values::arguments(site, arguments);
                        found
                            .calls
                            .push((at, site.record(call, path.start_position().row + 1, args)));
                    }
                    None => found.refused.push((at, "used as a value")),
                }
            }
        }
        Reached::Elsewhere => {}
        Reached::Unknown => site.refuse(found, name, "a use of it does not resolve"),
    }
}

fn library(site: &Site, call: Node, found: &mut Found) {
    let Some(function) = call.child_by_field_name("function") else {
        return;
    };
    let function = match function.kind() {
        "generic_function" => function.child_by_field_name("function").unwrap_or(function),
        _ => function,
    };
    let Some(arguments) = call.child_by_field_name("arguments") else {
        return;
    };
    if !matches!(function.kind(), "identifier" | "scoped_identifier") {
        return;
    }
    let Some(resolved) = site.model.resolve(function) else {
        return;
    };
    let Some((package, member)) = resolved.split_once("::") else {
        return;
    };
    let inside = site.model.dependency(package).is_some_and(|found| found.path.is_some());
    let declared = !site.table.at(&resolved, site.unit.root.as_deref()).is_empty();
    if Some(package) == site.crate_name || inside || declared {
        return;
    }
    let constructs = member
        .rsplit("::")
        .next()
        .is_some_and(|last| last.starts_with(char::is_uppercase));
    let args = values::arguments(site, arguments);
    let call = site.record(call, function.start_position().row + 1, args);
    found.library.push(LibraryCall {
        package: package.to_string(),
        member: member.to_string(),
        constructs,
        call,
    });
}

fn string(site: &Site, node: Node, found: &mut Found) {
    let value = site
        .file
        .text_of(node)
        .trim_start_matches('r')
        .trim_matches('#')
        .trim_matches('"');
    let name = value.rsplit("::").next().unwrap_or_default();
    site.refuse(found, name, "named in a string");
}

pub fn of(unit: &Unit, file: &SourceFile, table: &Table) -> Found {
    let _parents = ParentTable::of(file.tree.root_node());
    let crate_name = unit.module.as_deref().and_then(|module| module.split("::").next());
    let site = Site {
        unit,
        file,
        model: Model::of(file),
        table,
        crate_name,
    };
    let mut found = Found::default();
    walk(file.tree.root_node(), |node| match node.kind() {
        "identifier" if ancestor(node, &["token_tree"]).is_none() => mention(&site, node, &mut found),
        "call_expression" => library(&site, node, &mut found),
        "string_literal" | "raw_string_literal" if ancestor(node, &["attribute_item"]).is_some() => {
            string(&site, node, &mut found);
        }
        "token_tree" if ancestor(node, &["token_tree"]).is_none() => {
            macros::of(&site, node, &mut found);
        }
        _ => {}
    });
    found
}
