//! Other files of the project, and what a run knows about all of them.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::row_fetches::find::{Module, export_name};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{
    Class, Declaration, ExportDefaultDeclarationKind, Expression, Function, Statement, TSType, VariableDeclarator,
};
use std::path::Path;

const MAX_HOPS: usize = 6;

/// A parsed file with its names resolved.
pub struct File<'b> {
    pub module: Module<'b, 'b>,
    pub nodes: Nodes<'b>,
}

impl<'b> File<'b> {
    pub fn of(module: Module<'b, 'b>) -> File<'b> {
        File {
            module,
            nodes: Nodes::of(module.program),
        }
    }
}

/// What a top-level name of a file is declared as.
#[derive(Clone, Copy)]
pub enum Top<'b> {
    Variable(&'b VariableDeclarator<'b>),
    Function(&'b Function<'b>),
    Class(&'b Class<'b>),
    Value(&'b Expression<'b>),
}

impl<'b> Top<'b> {
    pub fn value(self) -> Option<&'b Expression<'b>> {
        match self {
            Top::Variable(declarator) => declarator.init.as_ref(),
            Top::Value(value) => Some(value),
            _ => None,
        }
    }

    pub fn written(self) -> Option<&'b TSType<'b>> {
        match self {
            Top::Variable(declarator) => declarator.type_annotation.as_ref().map(|found| &found.type_annotation),
            _ => None,
        }
    }
}

fn in_declaration<'b>(declaration: &'b Declaration<'b>, name: &str) -> Option<Top<'b>> {
    match declaration {
        Declaration::FunctionDeclaration(found) => {
            let named = found.id.as_ref().is_some_and(|id| id.name == name);
            named.then_some(Top::Function(found))
        }
        Declaration::ClassDeclaration(found) => {
            let named = found.id.as_ref().is_some_and(|id| id.name == name);
            named.then_some(Top::Class(found))
        }
        Declaration::VariableDeclaration(variables) => variables
            .declarations
            .iter()
            .find(|each| each.id.get_binding_identifier().is_some_and(|id| id.name == name))
            .map(Top::Variable),
        _ => None,
    }
}

fn here<'b>(module: Module<'b, 'b>, name: &str) -> Option<Top<'b>> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDeclaration(export) => in_declaration(&export.declaration, name),
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(found) => {
                let named = found.id.as_ref().is_some_and(|id| id.name == name);
                named.then_some(Top::Function(found))
            }
            _ => None,
        },
        other => in_declaration(other.as_declaration()?, name),
    })
}

fn default_export<'b>(module: Module<'b, 'b>) -> Option<Top<'b>> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(found) => Some(Top::Function(found)),
            ExportDefaultDeclarationKind::ClassDeclaration(found) => Some(Top::Class(found)),
            other => other.as_expression().map(|value| match value {
                Expression::Identifier(name) => here(module, &name.name).unwrap_or(Top::Value(value)),
                _ => Top::Value(value),
            }),
        },
        _ => None,
    })
}

/// Reads the project file that `source`, written in `module`, stands for.
pub fn with_file<R>(module: Module, source: &str, run: impl FnOnce(&File) -> R) -> Option<R> {
    let file = Modules::shared().followed(source, Path::new(module.path))?;
    with_path(&file, run)
}

pub fn with_path<R>(file: &Path, run: impl FnOnce(&File) -> R) -> Option<R> {
    let path = file.to_string_lossy().into_owned();
    let Ok(text) = crate::engine::encoding::read_typescript(file) else {
        note_unread(file);
        return None;
    };
    let read = |parsed: &ParsedFile| run(&File::of(Module::of(parsed)));
    let found = with_side_parsed(&path, &text, read);
    if found.is_none() {
        note_unread(file);
    }
    found
}

/// Visits the declaration that `name` stands for in `file`, through imports and re-exports.
pub fn declared<R>(file: &File, name: &str, visit: &mut dyn FnMut(&File, Top) -> R) -> Option<R> {
    declared_after(file, name, visit, 0)
}

fn declared_after<R>(file: &File, name: &str, visit: &mut dyn FnMut(&File, Top) -> R, hops: usize) -> Option<R> {
    if let Some(found) = here(file.module, name) {
        return Some(visit(file, found));
    }
    let (source, exported) = file.module.import(name)?;
    with_file(file.module, source, |other| {
        exported_as(other, exported, visit, hops + 1)
    })
    .flatten()
}

/// `declared` for a module whose names are not resolved yet.
pub fn declared_in<R>(module: Module, name: &str, visit: &mut dyn FnMut(&File, Top) -> R) -> Option<R> {
    let source = Path::new(module.path);
    match module.import(name) {
        Some((from, exported)) => with_file(module, from, |other| exported_as(other, exported, visit, 0)).flatten(),
        None => with_path(source, |file| declared(file, name, visit)).flatten(),
    }
}

pub fn exported_as<R>(file: &File, name: &str, visit: &mut dyn FnMut(&File, Top) -> R, hops: usize) -> Option<R> {
    if hops > MAX_HOPS {
        return None;
    }
    if name == "default"
        && let Some(found) = default_export(file.module)
    {
        return Some(visit(file, found));
    }
    if let Some(found) = here(file.module, name) {
        return Some(visit(file, found));
    }
    for statement in &file.module.program.body {
        let (specifiers, source) = match statement {
            Statement::ExportNamedDeclaration(export) => (&export.specifiers, None),
            Statement::ExportFromDeclaration(export) => (&export.specifiers, export.source.value.as_str()),
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                let source = export.source.value.as_str()?;
                let found = with_file(file.module, source, |other| exported_as(other, name, visit, hops + 1));
                match found.flatten() {
                    Some(found) => return Some(found),
                    None => continue,
                }
            }
            _ => continue,
        };
        let found = specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
        if let Some(local) = found.and_then(|found| export_name(&found.local)) {
            return match source {
                Some(source) => {
                    with_file(file.module, source, |other| exported_as(other, local, visit, hops + 1)).flatten()
                }
                None => match here(file.module, local) {
                    Some(found) => Some(visit(file, found)),
                    None => declared_after(file, local, visit, hops),
                },
            };
        }
    }
    None
}
