//! `module-values/module-facts.mts` `moduleFactsOf`: the imports, constants and exports of one file's top level.
use super::shapes::{Shape, shape_of};
use oxc_ast::ast::{
    Declaration, Expression, ImportDeclarationSpecifier, ModuleExportName, Program, Statement, VariableDeclaration,
    VariableDeclarationKind,
};
use std::collections::HashMap;

pub const DEFAULT_EXPORT: &str = "default";
pub const NAMESPACE_IMPORT: &str = "*";

/// `ImportedName`: a name a module exports, as written in an import of `source`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedName {
    pub source: String,
    pub name: String,
}

/// `ExportTarget`.
#[derive(Clone, Debug)]
pub enum Target {
    Local(String),
    Value(Shape),
    Forwarded(ImportedName),
}

/// `ModuleFacts`.
#[derive(Debug, Default)]
pub struct Facts {
    pub file: String,
    pub imports: HashMap<String, ImportedName>,
    pub values: HashMap<String, Shape>,
    pub exports: HashMap<String, Target>,
}

fn export_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.as_str().unwrap_or_default().to_string(),
        other => other.name().to_string(),
    }
}

fn import_entries(specifiers: &[ImportDeclarationSpecifier], source: &str, into: &mut HashMap<String, ImportedName>) {
    for specifier in specifiers {
        let (local, name) = match specifier {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(each) => (&each.local, DEFAULT_EXPORT.to_string()),
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(each) => (&each.local, NAMESPACE_IMPORT.to_string()),
            ImportDeclarationSpecifier::ImportSpecifier(each) => (&each.local, export_name(&each.imported)),
        };
        into.insert(
            local.name.to_string(),
            ImportedName {
                source: source.to_string(),
                name,
            },
        );
    }
}

fn value_entries(variables: &VariableDeclaration) -> Vec<(String, Shape)> {
    let constant = matches!(
        variables.kind,
        VariableDeclarationKind::Const | VariableDeclarationKind::AwaitUsing
    );
    let named = variables.declarations.iter().filter_map(|declarator| {
        let init = declarator.init.as_ref()?;
        Some((declarator.id.get_binding_identifier()?.name.to_string(), shape_of(init)))
    });
    if constant { named.collect() } else { Vec::new() }
}

fn bare_identifier<'a>(expression: &'a Expression) -> Option<&'a str> {
    match expression {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}

/// Facts of a parsed file, read as `ts.createSourceFile` statements are.
pub fn facts_of(file: &str, program: &Program) -> Facts {
    let mut facts = Facts {
        file: file.to_string(),
        ..Facts::default()
    };
    let (mut locals, mut defaults, mut forwards, mut declared) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                if let Some(specifiers) = &import.specifiers {
                    import_entries(
                        specifiers,
                        import.source.value.as_str().unwrap_or_default(),
                        &mut facts.imports,
                    );
                }
            }
            Statement::VariableDeclaration(variables) => facts.values.extend(value_entries(variables)),
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(variables) = &export.declaration {
                    for (name, shape) in value_entries(variables) {
                        declared.push((name.clone(), Target::Local(name.clone())));
                        facts.values.insert(name, shape);
                    }
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                for each in &export.specifiers {
                    locals.push((export_name(&each.exported), Target::Local(export_name(&each.local))));
                }
            }
            Statement::ExportFromDeclaration(export) => {
                for each in &export.specifiers {
                    let from = ImportedName {
                        source: export.source.value.as_str().unwrap_or_default().to_string(),
                        name: export_name(&each.local),
                    };
                    forwards.push((export_name(&each.exported), Target::Forwarded(from)));
                }
            }
            Statement::TSExportAssignment(export) => {
                if let Some(name) = bare_identifier(&export.expression) {
                    defaults.push((DEFAULT_EXPORT.to_string(), Target::Local(name.to_string())));
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                let Some(expression) = export.declaration.as_expression() else {
                    continue;
                };
                if let Some(name) = bare_identifier(expression) {
                    defaults.push((DEFAULT_EXPORT.to_string(), Target::Local(name.to_string())));
                } else if let shape @ (Shape::Call { .. } | Shape::Other) = shape_of(expression) {
                    declared.push((DEFAULT_EXPORT.to_string(), Target::Value(shape)));
                }
            }
            _ => {}
        }
    }
    facts
        .exports
        .extend(locals.into_iter().chain(defaults).chain(forwards).chain(declared));
    facts
}
