//! The function a name stands for, followed through imports and re-exports of project files, and whether what it
//! returns is new on every call.
use super::freshness::{Kind, Want, returned};
use super::returns::{self, Callable};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::support::nodes::is_hook_name;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier, ModuleExportName, Program,
    Statement,
};
use std::collections::HashSet;
use std::path::Path;

const MAX_DEPTH: usize = 8;

/// The export names already looked for on the way to one function, so that barrels that export each other end.
type Seen = HashSet<(String, String)>;

#[derive(Clone, Copy)]
pub struct Module<'b, 'a> {
    path: &'b str,
    program: &'b Program<'a>,
}

fn export_name<'b>(name: &'b ModuleExportName) -> Option<&'b str> {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.as_str(),
        ModuleExportName::IdentifierName(identifier) => Some(identifier.name.as_str()),
        ModuleExportName::IdentifierReference(identifier) => Some(identifier.name.as_str()),
    }
}

fn callable<'b, 'a>(value: &'b Expression<'a>) -> Option<Callable<'b, 'a>> {
    match value.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => returns::arrow(arrow),
        Expression::FunctionExpression(function) => returns::function(function),
        _ => None,
    }
}

fn declaration<'b, 'a>(declaration: &'b Declaration<'a>, name: &str) -> Option<Option<Callable<'b, 'a>>> {
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            let named = function.id.as_ref().is_some_and(|id| id.name == name);
            (named && function.body.is_some()).then(|| returns::function(function))
        }
        Declaration::VariableDeclaration(variables) => variables.declarations.iter().find_map(|each| {
            let named = each.id.get_binding_identifier().is_some_and(|id| id.name == name);
            let init = each.init.as_ref().filter(|_| named && variables.kind.is_const())?;
            Some(callable(init))
        }),
        _ => None,
    }
}

/// The function a module declares under `name` at its top level, or only one it exports there.
fn declared<'b, 'a>(module: Module<'b, 'a>, name: &str, exported: bool) -> Option<Option<Callable<'b, 'a>>> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDeclaration(export) => declaration(&export.declaration, name),
        Statement::ExportDefaultDeclaration(export) if !exported => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                let named = function.id.as_ref().is_some_and(|id| id.name == name);
                (named && function.body.is_some()).then(|| returns::function(function))
            }
            _ => None,
        },
        other => other
            .as_declaration()
            .filter(|_| !exported)
            .and_then(|found| declaration(found, name)),
    })
}

fn imported<'b>(module: Module<'b, '_>, name: &str) -> Option<(&'b str, &'b str)> {
    module.program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return None;
        };
        let source = import.source.value.as_str()?;
        import
            .specifiers
            .iter()
            .flatten()
            .find_map(|specifier| match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(each) if each.local.name == name => {
                    Some((source, export_name(&each.imported)?))
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(each) if each.local.name == name => {
                    Some((source, "default"))
                }
                _ => None,
            })
    })
}

fn local(module: Module, name: &str, want: &Want, depth: usize, seen: &mut Seen) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(found) = declared(module, name, false) {
        return returned(module, found?, want, depth + 1);
    }
    let (source, exported) = imported(module, name)?;
    from_file(module, source, exported, want, depth + 1, seen)
}

/// Whether what a call of the module-level `name` returns is new on each call.
pub fn named(module: Module, name: &str, want: &Want, depth: usize) -> Option<Kind> {
    local(module, name, want, depth, &mut Seen::new())
}

fn from_file(module: Module, source: &str, name: &str, want: &Want, depth: usize, seen: &mut Seen) -> Option<Kind> {
    let file = Modules::shared().project_file(source, Path::new(module.path))?;
    let path = file.to_string_lossy().into_owned();
    if !seen.insert((path.clone(), name.to_string())) {
        return None;
    }
    let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
        note_unread(&file);
        return None;
    };
    let read = |parsed: &ParsedFile| {
        exported(
            Module {
                path: &path,
                program: parsed.program,
            },
            name,
            want,
            depth,
            &mut *seen,
        )
    };
    with_side_parsed(&path, &text, read).unwrap_or_else(|| {
        note_unread(&file);
        None
    })
}

fn default_export(module: Module, want: &Want, depth: usize, seen: &mut Seen) -> Option<Kind> {
    let declaration = module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => Some(&export.declaration),
        _ => None,
    })?;
    match declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
            returned(module, returns::function(function)?, want, depth)
        }
        other => match other.as_expression()?.get_inner_expression() {
            Expression::Identifier(identifier) => local(module, identifier.name.as_str(), want, depth, seen),
            value => returned(module, callable(value)?, want, depth),
        },
    }
}

fn exported(module: Module, name: &str, want: &Want, depth: usize, seen: &mut Seen) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    if name == "default" {
        if let Some(found) = default_export(module, want, depth, seen) {
            return Some(found);
        }
    }
    for statement in &module.program.body {
        match statement {
            Statement::ExportNamedDeclaration(export) => {
                let found = export
                    .specifiers
                    .iter()
                    .find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    return local(module, export_name(&found.local)?, want, depth + 1, seen);
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let found = export
                    .specifiers
                    .iter()
                    .find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    let source = export.source.value.as_str()?;
                    return from_file(module, source, export_name(&found.local)?, want, depth + 1, seen);
                }
            }
            _ => {}
        }
    }
    if let Some(found) = declared(module, name, true) {
        return returned(module, found?, want, depth + 1);
    }
    module.program.body.iter().find_map(|statement| {
        let Statement::ExportAllDeclaration(export) = statement else {
            return None;
        };
        let source = export.source.value.as_str().filter(|_| export.exported.is_none())?;
        from_file(module, source, name, want, depth + 1, seen)
    })
}

/// What the component's file and the files it imports say about the value `hook` returns.
pub fn hook(file: &ParsedFile, hook: &str, want: &Want) -> Option<Kind> {
    if !is_hook_name(hook) {
        return None;
    }
    named(
        Module {
            path: file.path,
            program: file.program,
        },
        hook,
        want,
        0,
    )
}
