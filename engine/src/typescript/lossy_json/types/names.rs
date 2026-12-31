//! What a name of a type stands for in a module, followed through imports and exports.
use super::{Lost, MAX_DEPTH, Reading, declaration};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::row_fetches::find::{Module, export_name};
use oxc_ast::ast::{ExportDefaultDeclarationKind, Statement};
use std::path::Path;

impl Reading {
    /// Reads what a module says a name is. Whether it says anything.
    pub(super) fn named(&mut self, module: Module, name: &str, given: &[Vec<Lost>], hops: usize) -> bool {
        if let Some(found) = module
            .program
            .body
            .iter()
            .find_map(|statement| declaration(statement, name))
        {
            if given.is_empty() && !self.seen.insert((module.path.to_string(), name.to_string())) {
                return true;
            }
            self.declared(module, found, given, hops);
            return true;
        }
        match module.import(name) {
            Some((source, exported)) => {
                self.file(module, source, exported, given, hops + 1);
                true
            }
            None => false,
        }
    }

    pub(super) fn file(&mut self, module: Module, source: &str, name: &str, given: &[Vec<Lost>], hops: usize) -> bool {
        let Some(file) = Modules::shared()
            .followed(source, Path::new(module.path))
            .filter(|_| hops <= MAX_DEPTH)
        else {
            return false;
        };
        let path = file.to_string_lossy().into_owned();
        let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
            note_unread(&file);
            return false;
        };
        let read = |parsed: &ParsedFile| self.exported(Module::of(parsed), name, given, hops);
        with_side_parsed(&path, &text, read).unwrap_or_else(|| {
            note_unread(&file);
            false
        })
    }

    fn exported(&mut self, module: Module, name: &str, given: &[Vec<Lost>], hops: usize) -> bool {
        if !self.searched.insert((module.path.to_string(), name.to_string())) {
            return false;
        }
        if name == "default"
            && let Some(local) = default_name(module)
        {
            return self.named(module, local, given, hops + 1);
        }
        for statement in &module.program.body {
            let (specifiers, source) = match statement {
                Statement::ExportNamedDeclaration(export) => (&export.specifiers, None),
                Statement::ExportFromDeclaration(export) => (&export.specifiers, export.source.value.as_str()),
                _ => continue,
            };
            let found = specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
            if let Some(local) = found.and_then(|found| export_name(&found.local)) {
                return match source {
                    Some(source) => self.file(module, source, local, given, hops + 1),
                    None => self.named(module, local, given, hops + 1),
                };
            }
        }
        if self.named(module, name, given, hops) {
            return true;
        }
        module.program.body.iter().any(|statement| match statement {
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => export
                .source
                .value
                .as_str()
                .is_some_and(|source| self.file(module, source, name, given, hops + 1)),
            _ => false,
        })
    }
}

fn default_name<'b>(module: Module<'b, '_>) -> Option<&'b str> {
    module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::Identifier(name) => Some(name.name.as_str()),
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(found) => Some(found.id.name.as_str()),
            ExportDefaultDeclarationKind::ClassDeclaration(found) => found.id.as_ref().map(|id| id.name.as_str()),
            _ => None,
        },
        _ => None,
    })
}
