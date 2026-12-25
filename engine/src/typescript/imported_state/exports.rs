//! What a project file declares under an exported name, followed through re-exports and imports.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::row_fetches::find::{Module, export_name};
use oxc_ast::ast::Statement;
use oxc_ast::ast::{Class, Declaration, ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier};
use oxc_span::GetSpan;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const MAX_HOPS: usize = 8;

/// The declaration that owns a value, so that one object is told once.
pub type Key = (String, u32);

pub enum Declared<'b, 'a> {
    Value(&'b Expression<'a>),
    Class(&'b Class<'a>),
    Namespace(PathBuf),
}

pub type Then<'t> = dyn FnMut(Module<'_, '_>, Declared<'_, '_>, u32) -> Option<Key> + 't;

fn declared(module: Module, declaration: &Declaration, name: &str, then: &mut Then) -> Option<Option<Key>> {
    match declaration {
        Declaration::VariableDeclaration(variables) => variables.declarations.iter().find_map(|each| {
            let named = each.id.get_binding_identifier().is_some_and(|id| id.name == name);
            named.then(|| {
                each.init
                    .as_ref()
                    .and_then(|init| then(module, Declared::Value(init), each.span.start))
            })
        }),
        Declaration::ClassDeclaration(class) => {
            let named = class.id.as_ref().is_some_and(|id| id.name == name);
            named.then(|| then(module, Declared::Class(class), class.span.start))
        }
        _ => None,
    }
}

fn namespace(module: Module, source: &str, at: u32, then: &mut Then) -> Option<Key> {
    let file = Modules::shared().followed(source, Path::new(module.path))?;
    then(module, Declared::Namespace(file), at)
}

fn imported(module: Module, name: &str, hops: usize, then: &mut Then) -> Option<Key> {
    let found = module.program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return None;
        };
        let source = import.source.value.as_str()?;
        import
            .specifiers
            .iter()
            .flatten()
            .filter(|each| each.local().name == name)
            .find_map(|each| match each {
                ImportDeclarationSpecifier::ImportSpecifier(each) => Some((source, export_name(&each.imported))),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some((source, Some("default"))),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => Some((source, None)),
            })
    });
    match found? {
        (source, Some(export)) => from(module, source, export, hops + 1, then),
        (source, None) => namespace(module, source, 0, then),
    }
}

/// What `name` stands for at the top level of `module`.
pub fn local(module: Module, name: &str, hops: usize, then: &mut Then) -> Option<Key> {
    if hops > MAX_HOPS {
        return None;
    }
    let found = module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDeclaration(export) => declared(module, &export.declaration, name, then),
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                let named = class.id.as_ref().is_some_and(|id| id.name == name);
                named.then(|| then(module, Declared::Class(class), class.span.start))
            }
            _ => None,
        },
        other => other
            .as_declaration()
            .and_then(|found| declared(module, found, name, then)),
    });
    match found {
        Some(answer) => answer,
        None => imported(module, name, hops, then),
    }
}

fn exported(module: Module, name: &str, hops: usize, then: &mut Then) -> Option<Key> {
    for statement in &module.program.body {
        match statement {
            Statement::ExportDefaultDeclaration(export) if name == "default" => {
                return match &export.declaration {
                    ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                        then(module, Declared::Class(class), class.span.start)
                    }
                    other => match other.as_expression()?.get_inner_expression() {
                        Expression::Identifier(identifier) => local(module, &identifier.name, hops + 1, then),
                        value => then(module, Declared::Value(value), value.span().start),
                    },
                };
            }
            Statement::ExportDeclaration(export) => {
                if let Some(answer) = declared(module, &export.declaration, name, then) {
                    return answer;
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                let found = export
                    .specifiers
                    .iter()
                    .find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    return local(module, export_name(&found.local)?, hops + 1, then);
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let found = export
                    .specifiers
                    .iter()
                    .find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    let source = export.source.value.as_str()?;
                    return from(module, source, export_name(&found.local)?, hops + 1, then);
                }
            }
            Statement::ExportAllDeclaration(export) => {
                if export.exported.as_ref().and_then(export_name) == Some(name) {
                    return namespace(module, export.source.value.as_str()?, export.span.start, then);
                }
            }
            _ => {}
        }
    }
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
            from(module, export.source.value.as_str()?, name, hops + 1, then)
        }
        _ => None,
    })
}

thread_local! {
    /// The exports being looked for, so that barrels that export each other end.
    static LOOKING: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// The export `name` of the project file `file`.
pub fn of(file: &Path, name: &str, hops: usize, then: &mut Then) -> Option<Key> {
    if hops > MAX_HOPS {
        return None;
    }
    let path = file.to_string_lossy().into_owned();
    let wanted = (path.clone(), name.to_string());
    if LOOKING.with_borrow(|looking| looking.contains(&wanted)) {
        return None;
    }
    let Ok(text) = crate::engine::encoding::read_typescript(file) else {
        note_unread(file);
        return None;
    };
    let read = |parsed: &ParsedFile| exported(Module::of(parsed), name, hops, then);
    LOOKING.with_borrow_mut(|looking| looking.push(wanted));
    let found = with_side_parsed(&path, &text, read).unwrap_or_else(|| {
        note_unread(file);
        None
    });
    LOOKING.with_borrow_mut(Vec::pop);
    found
}

fn from(module: Module, source: &str, name: &str, hops: usize, then: &mut Then) -> Option<Key> {
    let file = Modules::shared().followed(source, Path::new(module.path))?;
    of(&file, name, hops, then)
}
