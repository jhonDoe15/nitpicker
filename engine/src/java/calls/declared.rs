use super::{Request, Unit, refuse};
use crate::context::calls::{Function, Parameter, ReturnType};
use crate::engine::source::{children, walk};
use crate::java::fields::Fields;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{Resolver, enclosing_type};
use rayon::prelude::*;
use std::collections::HashMap;
use tree_sitter::Node;

pub struct Declared {
    pub class: String,
    pub method: String,
    pub erased: Vec<String>,
    pub varargs: bool,
    pub function: Function,
}

pub struct Table {
    pub list: Vec<Declared>,
    named: HashMap<String, Vec<usize>>,
}

impl Table {
    pub fn named(&self, method: &str) -> &[usize] {
        self.named.get(method).map_or(&[], Vec::as_slice)
    }

    pub fn find(&self, class: &str, method: &str, erased: &[String]) -> Option<usize> {
        let same: Vec<usize> = self
            .named(method)
            .iter()
            .copied()
            .filter(|at| self.list[*at].class == class && self.list[*at].erased.len() == erased.len())
            .collect();
        match same.as_slice() {
            [one] => Some(*one),
            several => several.iter().copied().find(|at| self.list[*at].erased == erased),
        }
    }
}

fn mentions(units: &[Unit]) -> HashMap<String, usize> {
    let mut found = HashMap::new();
    for unit in units {
        walk(unit.file.tree.root_node(), |node: Node| {
            if node.kind() == "type_identifier" {
                *found.entry(unit.file.text_of(node).to_string()).or_insert(0) += 1;
            }
        });
    }
    found
}

fn one(
    project: &JavaProject,
    request: &Request,
    unit: &Unit,
    resolver: &Resolver,
    node: Node,
    types: &HashMap<String, usize>,
    subclasses: &refuse::Subclasses,
) -> Option<Declared> {
    let file = &unit.file;
    let class = enclosing_type(file, &unit.scope, node)?;
    let info = project.index.get(&class)?;
    let name = file.text_of(node.field("name")?).to_string();
    let list = node.field("parameters");
    let (erased, _, varargs) = resolver.parameters(list);
    let params: Vec<Parameter> = list
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .map(|part| {
            let declarator = children(part).into_iter().find(|child| child.kind() == "variable_declarator");
            let written = part.field("name").or_else(|| declarator.and_then(|found| found.field("name")));
            let rest = part.kind() == "spread_parameter";
            Parameter {
                name: written.map_or_else(String::new, |it| file.text_of(it).to_string()),
                optional: false,
                rest,
            }
        })
        .collect();
    let returned = node.field("type").filter(|kind| kind.kind() != "void_type");
    let return_type = returned.map(|kind| {
        let text = file.text_of(kind).to_string();
        let bare = text.split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_string();
        let named = matches!(kind.kind(), "type_identifier" | "scoped_type_identifier" | "generic_type");
        let shared = types.get(&bare).is_some_and(|times| *times > 1);
        ReturnType { text, named, shared }
    });
    let asynchronous = return_type.as_ref().is_some_and(|kind| {
        ["CompletableFuture", "CompletionStage", "Future"].iter().any(|future| kind.text.starts_with(future))
    });
    let shown = class.strip_prefix(&format!("{}.", unit.scope.package)).unwrap_or(&class);
    let method = refuse::Method { node, info, name: &name, parameters: erased.len() };
    let found = refuse::declaration(project, request, unit, resolver, subclasses, &method);
    let exported = refuse::visible(node, info.is_interface);
    Some(Declared {
        erased: erased.iter().map(|kind| kind.name()).collect(),
        varargs,
        function: Function {
            file: unit.relative.clone(),
            line: node.field("name").map_or(0, |it| it.start_position().row + 1),
            name: format!("{shown}.{name}"),
            exported,
            params,
            return_type,
            asynchronous,
            incomplete: found.map(String::from),
            calls: Vec::new(),
        },
        method: name,
        class,
    })
}

pub fn of(project: &JavaProject, request: &Request, units: &[Unit]) -> Table {
    let types = mentions(units);
    let subclasses = refuse::subclasses(project);
    let found: Vec<Vec<Declared>> = units
        .par_iter()
        .map(|unit| {
            let resolver = Resolver::new(&project.index, &unit.file, &unit.scope);
            let mut found = Vec::new();
            walk(unit.file.tree.root_node(), |node| {
                if node.kind() == "method_declaration" {
                    found.extend(one(project, request, unit, &resolver, node, &types, &subclasses));
                }
            });
            found
        })
        .collect();
    let list: Vec<Declared> = found.into_iter().flatten().collect();
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    for (at, declared) in list.iter().enumerate() {
        named.entry(declared.method.clone()).or_default().push(at);
    }
    Table { list, named }
}
