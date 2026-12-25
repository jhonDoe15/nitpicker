//! What a module declares, imports and passes on.
use super::super::model::{Import, Names};
use crate::typescript::ParsedFile;
use crate::typescript::context::module::{self, Export};
use oxc_ast::ast::{Declaration, ImportDeclarationSpecifier, Statement};

fn declared(statement: &Statement) -> Option<String> {
    let declaration = match statement {
        Statement::ExportDeclaration(export) => &export.declaration,
        other => other.as_declaration()?,
    };
    let id = match declaration {
        Declaration::TSTypeAliasDeclaration(alias) => &alias.id,
        Declaration::TSInterfaceDeclaration(interface) => &interface.id,
        Declaration::TSEnumDeclaration(listed) => &listed.id,
        Declaration::ClassDeclaration(class) => class.id.as_ref()?,
        _ => return None,
    };
    Some(id.name.to_string())
}

pub fn of(parsed: &ParsedFile, file: &str) -> Names {
    let mut names = Names::default();
    for statement in &parsed.program.body {
        names.types.extend(declared(statement));
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let source = import.source.value.as_str().unwrap_or_default();
        for specifier in import.specifiers.iter().flatten() {
            let name = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => named.imported.name().to_string(),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => "default".to_string(),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => "*".to_string(),
            };
            let import = Import {
                source: source.to_string(),
                name,
            };
            names.imports.insert(specifier.local().name.to_string(), import);
        }
    }
    for export in module::of(parsed, file).exports {
        match export {
            Export::From {
                exported: Some(exported),
                imported,
                source,
            } => {
                let name = imported.unwrap_or_else(|| "*".to_string());
                names.passed_on.insert(exported, Import { source, name });
            }
            Export::From {
                exported: None, source, ..
            } => names.wildcards.push(source),
            Export::Local { .. } => {}
        }
    }
    names
}
