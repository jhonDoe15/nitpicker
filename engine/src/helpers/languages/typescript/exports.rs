use crate::typescript::ParsedFile;
use crate::typescript::structure::reuse::FileFacts;
use crate::typescript::structure::reuse::definitions::{self, Declared as Top};
use oxc_ast::ast::{ImportOrExportKind, ModuleExportName, Statement};
use std::collections::{HashMap, HashSet};

fn written(name: &ModuleExportName) -> Option<String> {
    name.identifier_name().map(|name| name.to_string())
}

pub fn erased(file: &ParsedFile) -> HashSet<String> {
    let mut found = HashSet::new();
    for statement in &file.program.body {
        let (specifiers, all) = match statement {
            Statement::ExportNamedDeclaration(export) => (&export.specifiers, export.export_kind),
            Statement::ExportFromDeclaration(export) => (&export.specifiers, export.export_kind),
            _ => continue,
        };
        let types = specifiers
            .iter()
            .filter(|one| all == ImportOrExportKind::Type || one.export_kind == ImportOrExportKind::Type);
        found.extend(types.filter_map(|one| written(&one.exported)));
    }
    found
}

pub fn names(file: &ParsedFile, facts: &FileFacts, erased: &HashSet<String>) -> HashMap<String, Vec<String>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for top in definitions::tops(file).into_iter().filter(|top| top.exported) {
        let names: Vec<String> = match &top.declared {
            Top::Function(function) => function.id.iter().map(|id| id.name.to_string()).collect(),
            Top::Class(class) => class.id.iter().map(|id| id.name.to_string()).collect(),
            Top::Variable(variables) => variables
                .declarations
                .iter()
                .flat_map(|declarator| declarator.id.get_binding_identifiers())
                .map(|id| id.name.to_string())
                .collect(),
            _ => Vec::new(),
        };
        for name in names {
            let exported = if top.is_default {
                "default".to_string()
            } else {
                name.clone()
            };
            found.entry(name).or_default().push(exported);
        }
    }
    for local in facts
        .exports
        .locals
        .iter()
        .filter(|local| !erased.contains(&local.exported))
    {
        found
            .entry(local.local.clone())
            .or_default()
            .push(local.exported.clone());
    }
    found
}
