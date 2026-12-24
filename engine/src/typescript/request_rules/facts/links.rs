//! The names a file imports and exports, by the name they are asked for.
use crate::typescript::ParsedFile;
use crate::typescript::structure::reuse::modules;
use oxc_ast::ast::{BindingPattern, Declaration, ExportDefaultDeclarationKind, Statement};
use std::collections::HashMap;

pub struct Imported {
    pub source: String,
    pub name: String,
    /// Nothing of the import is left in the compiled code.
    pub is_type: bool,
}

#[derive(Default)]
pub struct Links {
    pub imports: HashMap<String, Imported>,
    /// Exported name to the name in this file, whatever it stands for.
    pub exports: HashMap<String, String>,
    pub passed_on: HashMap<String, Imported>,
    pub stars: Vec<String>,
}

fn declared(declaration: &Declaration) -> Option<String> {
    match declaration {
        Declaration::ClassDeclaration(class) => class.id.as_ref().map(|name| name.name.to_string()),
        Declaration::FunctionDeclaration(function) => function.id.as_ref().map(|name| name.name.to_string()),
        Declaration::TSInterfaceDeclaration(interface) => Some(interface.id.name.to_string()),
        Declaration::TSTypeAliasDeclaration(alias) => Some(alias.id.name.to_string()),
        Declaration::TSEnumDeclaration(list) => Some(list.id.name.to_string()),
        Declaration::VariableDeclaration(variable) => match &variable.declarations.first()?.id {
            BindingPattern::BindingIdentifier(name) => Some(name.name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

impl Links {
    pub fn of(parsed: &ParsedFile) -> Links {
        let mut links = Links::default();
        for import in modules::imports(parsed) {
            let imported = |name: &str, is_type: bool| Imported {
                source: import.specifier.clone(),
                name: name.to_string(),
                is_type,
            };
            if let Some(local) = &import.default_name {
                links.imports.insert(local.clone(), imported("default", import.type_only));
            }
            if let Some(local) = &import.namespace_name {
                links.imports.insert(local.clone(), imported("*", import.type_only));
            }
            for named in &import.named {
                links.imports.insert(named.local.clone(), imported(&named.imported, named.type_only));
            }
        }
        let exports = modules::exports(parsed);
        links.exports.extend(exports.locals.into_iter().map(|one| (one.exported, one.local)));
        for passed in exports.reexports {
            if passed.star {
                links.stars.push(passed.specifier);
                continue;
            }
            for name in passed.names {
                let source = passed.specifier.clone();
                links.passed_on.insert(name.exported, Imported { source, name: name.imported, is_type: false });
            }
        }
        for statement in &parsed.program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    links.exports.extend(declared(&export.declaration).map(|name| (name.clone(), name)));
                }
                Statement::ExportDefaultDeclaration(export) => {
                    let id = match &export.declaration {
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
                        ExportDefaultDeclarationKind::FunctionDeclaration(function) => function.id.as_ref(),
                        _ => None,
                    };
                    links.exports.extend(id.map(|name| ("default".to_string(), name.name.to_string())));
                }
                _ => {}
            }
        }
        links
    }
}
