//! What a constant of another module holds.
use super::super::{Reader, Texts};
use crate::typescript::knip::loaded_folders::paths::module::{DEFAULT, Module, WHOLE};
use crate::typescript::knip::loaded_folders::read_module;
use crate::typescript::resolve::Modules;
use oxc_ast::ast::{BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Statement};
use oxc_semantic::SymbolId;

/// How many modules may stand between a use of a constant and its value.
const MAX_MODULES: usize = 4;

enum Found<'b> {
    Value(&'b Expression<'b>),
    Elsewhere(String, String),
}

fn declared<'b>(declaration: &'b Declaration<'b>, name: &str) -> Option<&'b Expression<'b>> {
    let Declaration::VariableDeclaration(variables) = declaration else {
        return None;
    };
    let named = variables
        .declarations
        .iter()
        .find(|each| matches!(&each.id, BindingPattern::BindingIdentifier(id) if id.name == name))?;
    named.init.as_ref().filter(|_| variables.kind.is_const())
}

fn local<'b>(module: &Module<'b>, name: &str) -> Option<Found<'b>> {
    let scoping = module.semantic.scoping();
    let symbol = scoping.get_binding(scoping.root_scope_id(), name.into())?;
    if let Some((source, name)) = module.imported_symbol(symbol) {
        return Some(Found::Elsewhere(source, name));
    }
    module.constant(symbol).map(Found::Value)
}

fn exported<'b>(module: &Module<'b>, name: &str) -> Vec<Found<'b>> {
    let mut stars = Vec::new();
    for statement in &module.parsed.program.body {
        let found = match statement {
            Statement::ExportDeclaration(export) => declared(&export.declaration, name).map(Found::Value),
            Statement::ExportNamedDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named.and_then(|each| local(module, &each.local.name()))
            }
            Statement::ExportFromDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named
                    .zip(export.source.value.as_str())
                    .map(|(each, source)| Found::Elsewhere(source.to_string(), each.local.name().to_string()))
            }
            Statement::ExportAllDeclaration(export) if export.exported.is_none() && name != DEFAULT => {
                let source = export.source.value.as_str();
                stars.extend(source.map(|source| Found::Elsewhere(source.to_string(), name.to_string())));
                None
            }
            Statement::ExportDefaultDeclaration(export) if name == DEFAULT => match &export.declaration {
                ExportDefaultDeclarationKind::Identifier(id) => local(module, &id.name),
                other => other.as_expression().map(Found::Value),
            },
            _ => None,
        };
        if let Some(found) = found {
            return vec![found];
        }
    }
    stars
}

impl Reader<'_, '_> {
    /// What `ask` finds in the constant that an imported name stands for; nothing for a name that is not imported from
    /// a module of the project, or whose value is not spelled out.
    pub(in super::super) fn of_import(
        &self,
        symbol: SymbolId,
        ask: impl for<'r, 'x> Fn(&'r Reader<'r, 'x>, &'x Expression<'x>) -> Texts,
    ) -> Option<Texts> {
        let (source, name) = self.module.imported_symbol(symbol).filter(|(_, name)| name != WHOLE)?;
        self.constant_of(&source, &name, &ask)
    }

    fn constant_of(
        &self,
        source: &str,
        name: &str,
        ask: &dyn for<'r, 'x> Fn(&'r Reader<'r, 'x>, &'x Expression<'x>) -> Texts,
    ) -> Option<Texts> {
        if self.modules >= MAX_MODULES {
            return None;
        }
        let file = Modules::shared().followed(source, &self.module.file)?;
        read_module(&file, |module| {
            let reader = Reader {
                modules: self.modules + 1,
                ..Reader::of(module, self.root)
            };
            exported(module, name).into_iter().find_map(|found| match found {
                Found::Value(value) => {
                    let texts: Texts = ask(&reader, value)
                        .into_iter()
                        .filter(|text| text.start.is_none())
                        .collect();
                    (!texts.is_empty()).then_some(texts)
                }
                Found::Elsewhere(source, name) => reader.constant_of(&source, &name, ask),
            })
        })?
    }
}
