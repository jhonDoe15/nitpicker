mod read;

use super::{Request, Unit, refuse};
use crate::context::calls::Function;
use crate::engine::source::{ParentTable, walk};
use crate::java::fields::Fields;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{Resolver, enclosing_type};
use rayon::prelude::*;
use read::Reading;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub struct Declared {
    pub class: String,
    pub method: String,
    pub erased: Vec<String>,
    pub varargs: bool,
    pub dynamic: bool,
    pub generic: Vec<bool>,
    pub function: Function,
}

#[derive(Default)]
pub struct Table {
    pub list: Vec<Declared>,
    named: HashMap<String, Vec<usize>>,
    members: HashMap<(String, String), Vec<usize>>,
    classes: HashMap<String, Vec<usize>>,
    constants: HashSet<(String, String)>,
    pub families: refuse::Families,
}

impl Table {
    pub fn named(&self, method: &str) -> &[usize] {
        self.named.get(method).map_or(&[], Vec::as_slice)
    }

    pub fn members(&self, class: &str, method: &str) -> &[usize] {
        self.members
            .get(&(class.to_string(), method.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    pub fn of_class(&self, class: &str) -> &[usize] {
        self.classes.get(class).map_or(&[], Vec::as_slice)
    }

    pub fn enum_constant(&self, class: &str, name: &str) -> bool {
        self.constants.contains(&(class.to_string(), name.to_string()))
    }

    pub fn find(&self, class: &str, method: &str, erased: &[String]) -> Option<usize> {
        let members = self.members(class, method).iter().copied();
        let same: Vec<usize> = members
            .filter(|at| self.list[*at].erased.len() == erased.len())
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

fn constants(units: &[Unit]) -> HashSet<(String, String)> {
    let mut found = HashSet::new();
    for unit in units {
        let _parents = ParentTable::of(unit.file.tree.root_node());
        walk(unit.file.tree.root_node(), |node: Node| {
            let name = node.field("name").filter(|_| node.kind() == "enum_constant");
            if let (Some(name), Some(class)) = (name, enclosing_type(&unit.file, &unit.scope, node)) {
                found.insert((class, unit.file.text_of(name).to_string()));
            }
        });
    }
    found
}

pub fn of(project: &JavaProject, request: &Request, units: &[Unit]) -> Table {
    let types = mentions(units);
    let subclasses = refuse::subclasses(project);
    let found: Vec<Vec<Declared>> = units
        .par_iter()
        .map(|unit| {
            let _parents = ParentTable::of(unit.file.tree.root_node());
            let reading = Reading {
                project,
                request,
                unit,
                resolver: Resolver::new(&project.index, &unit.file, &unit.scope),
                types: &types,
                subclasses: &subclasses,
            };
            let mut found = Vec::new();
            walk(unit.file.tree.root_node(), |node| {
                if node.kind() == "method_declaration" {
                    found.extend(reading.method(node));
                }
            });
            found
        })
        .collect();
    let list: Vec<Declared> = found.into_iter().flatten().collect();
    let mut table = Table {
        list: Vec::new(),
        constants: constants(units),
        ..Table::default()
    };
    for (at, declared) in list.iter().enumerate() {
        table.named.entry(declared.method.clone()).or_default().push(at);
        table
            .members
            .entry((declared.class.clone(), declared.method.clone()))
            .or_default()
            .push(at);
        table.classes.entry(declared.class.clone()).or_default().push(at);
    }
    let members = |class: &str, method: &str| table.members(class, method).to_vec();
    table.families = refuse::families(project, &subclasses, &list, &members);
    table.list = list;
    table
}
