//! Imports, exports, dynamic loads and JSX tags of one file.
use super::definitions::Definition;
use super::references::by_code_unit;
use crate::typescript::ParsedFile;
use crate::typescript::strings::Halves;
use crate::typescript::tree::Tree;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, IdentifierReference,
    ImportDeclarationSpecifier, ImportOrExportKind, ModuleExportName, Statement,
};
use oxc_span::GetSpan;
use serde::Serialize;
use std::collections::HashSet;

pub const DEFAULT_EXPORT: &str = "default";
/// The names that stand for all of a module's exports, and for all but the default, where exports are followed.
pub const EVERYTHING: &str = "<everything>";
pub const NAMED_EXPORTS: &str = "<named exports>";

#[derive(Serialize, Debug, Clone)]
pub struct NamedImport {
    pub imported: String,
    pub local: String,
    #[serde(rename = "typeOnly")]
    pub type_only: bool,
}

#[derive(Serialize, Debug, Clone)]
pub struct Import {
    pub specifier: String,
    #[serde(rename = "defaultName", skip_serializing_if = "Option::is_none")]
    pub default_name: Option<String>,
    #[serde(rename = "namespaceName", skip_serializing_if = "Option::is_none")]
    pub namespace_name: Option<String>,
    #[serde(rename = "typeOnly")]
    pub type_only: bool,
    pub named: Vec<NamedImport>,
}

#[derive(Serialize, Debug, Clone)]
pub struct LocalExport {
    pub local: String,
    pub exported: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct NamespaceExport {
    pub specifier: String,
    pub name: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct NamedExport {
    pub imported: String,
    pub exported: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct Reexport {
    pub specifier: String,
    pub star: bool,
    pub names: Vec<NamedExport>,
}

#[derive(Serialize, Debug, Default, Clone)]
pub struct Exports {
    pub aliases: Vec<LocalExport>,
    pub locals: Vec<LocalExport>,
    pub namespaces: Vec<NamespaceExport>,
    pub reexports: Vec<Reexport>,
}

impl Exports {
    /// The names a definition is exported by, that of its own `export` first.
    pub fn names_of(&self, definition: &Definition) -> Vec<String> {
        let own = definition.exported.then(|| match definition.is_default {
            true => DEFAULT_EXPORT.to_string(),
            false => definition.name.clone(),
        });
        let listed = self.locals.iter().filter(|export| export.local == definition.name);
        own.into_iter()
            .chain(listed.map(|export| export.exported.clone()))
            .collect()
    }
}

/// Whether a framework calls an export by this name: the default export, or the handler of an HTTP method.
pub fn is_entry_name(name: &str) -> bool {
    matches!(
        name,
        DEFAULT_EXPORT | "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    )
}

fn export_name(halves: Halves, name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::IdentifierName(name) => name.name.to_string(),
        ModuleExportName::IdentifierReference(name) => name.name.to_string(),
        ModuleExportName::StringLiteral(name) => halves.string(name.value),
    }
}

pub fn imports(file: &ParsedFile) -> Vec<Import> {
    let halves = file.halves;
    let mut found = Vec::new();
    for statement in &file.program.body {
        let Statement::ImportDeclaration(declaration) = statement else {
            continue;
        };
        let Some(specifiers) = &declaration.specifiers else {
            continue;
        };
        let type_only = declaration.import_kind == ImportOrExportKind::Type;
        let mut import = Import {
            specifier: halves.string(declaration.source.value),
            default_name: None,
            namespace_name: None,
            type_only,
            named: Vec::new(),
        };
        for specifier in specifiers {
            match specifier {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    import.default_name = Some(default.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    import.namespace_name = Some(namespace.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportSpecifier(named) => import.named.push(NamedImport {
                    imported: export_name(halves, &named.imported),
                    local: named.local.name.to_string(),
                    type_only: type_only || named.import_kind == ImportOrExportKind::Type,
                }),
            }
        }
        found.push(import);
    }
    found
}

fn string_like(halves: Halves, expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(halves.string(literal.value)),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Some(template.quasis.first().map_or_default(|quasi| halves.template(quasi)))
        }
        _ => None,
    }
}

pub fn dynamic_imports(halves: Halves, tree: &Tree) -> Vec<String> {
    let mut found: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|node| match node.kind {
            AstKind::ImportExpression(import) => string_like(halves, &import.source),
            AstKind::CallExpression(call) => match (&call.callee, call.arguments.first()) {
                (Expression::Identifier(callee), Some(first)) if callee.name == "require" => match first {
                    Argument::SpreadElement(_) => None,
                    argument => string_like(halves, argument.to_expression()),
                },
                _ => None,
            },
            _ => None,
        })
        .collect();
    found.sort_by(|left, right| by_code_unit(left, right));
    found
}

/// The declarators of `export const a = b`, which give an export another name.
fn aliases<'a>(declaration: &'a Declaration<'a>) -> impl Iterator<Item = (&'a str, &'a IdentifierReference<'a>)> {
    let declarators = match declaration {
        Declaration::VariableDeclaration(variable) => variable.declarations.as_slice(),
        _ => &[],
    };
    declarators
        .iter()
        .filter_map(|declarator| match (&declarator.id, &declarator.init) {
            (BindingPattern::BindingIdentifier(name), Some(Expression::Identifier(read))) => {
                Some((name.name.as_str(), &**read))
            }
            _ => None,
        })
}

/// Where the names start that `export const a = b` reads only to export them under another one.
pub fn alias_reads(file: &ParsedFile) -> HashSet<u32> {
    let exported = file.program.body.iter().filter_map(|statement| match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => None,
    });
    exported.flat_map(aliases).map(|(_, read)| read.span.start).collect()
}

pub fn exports(file: &ParsedFile) -> Exports {
    let halves = file.halves;
    let mut exports = Exports::default();
    let mut defaults = Vec::new();
    for statement in &file.program.body {
        match statement {
            Statement::ExportDeclaration(export) => {
                let names = aliases(&export.declaration).map(|(name, read)| LocalExport {
                    local: read.name.to_string(),
                    exported: name.to_string(),
                });
                exports.aliases.extend(names);
            }
            Statement::ExportNamedDeclaration(export) => {
                exports
                    .locals
                    .extend(export.specifiers.iter().map(|specifier| LocalExport {
                        local: export_name(halves, &specifier.local),
                        exported: export_name(halves, &specifier.exported),
                    }));
            }
            Statement::ExportFromDeclaration(export) => exports.reexports.push(Reexport {
                specifier: halves.string(export.source.value),
                star: false,
                names: export
                    .specifiers
                    .iter()
                    .map(|specifier| NamedExport {
                        imported: export_name(halves, &specifier.local),
                        exported: export_name(halves, &specifier.exported),
                    })
                    .collect(),
            }),
            Statement::ExportAllDeclaration(export) => {
                let specifier = halves.string(export.source.value);
                match &export.exported {
                    Some(name) => exports.namespaces.push(NamespaceExport {
                        specifier,
                        name: export_name(halves, name),
                    }),
                    None => exports.reexports.push(Reexport {
                        specifier,
                        star: true,
                        names: Vec::new(),
                    }),
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::Identifier(read) = &export.declaration {
                    defaults.push(LocalExport {
                        local: read.name.to_string(),
                        exported: DEFAULT_EXPORT.to_string(),
                    });
                }
            }
            Statement::TSExportAssignment(export) => {
                if let Expression::Identifier(read) = &export.expression {
                    defaults.push(LocalExport {
                        local: read.name.to_string(),
                        exported: DEFAULT_EXPORT.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    exports.locals.extend(defaults);
    exports
}

pub fn jsx_tags(file: &ParsedFile, tree: &Tree) -> Vec<String> {
    let mut tags: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|node| match node.kind {
            AstKind::JSXOpeningElement(element) => {
                let span = element.name.span();
                Some(file.slice(span.start, span.end).to_string())
            }
            _ => None,
        })
        .collect();
    tags.sort_by(|left, right| by_code_unit(left, right));
    tags.dedup();
    tags
}
