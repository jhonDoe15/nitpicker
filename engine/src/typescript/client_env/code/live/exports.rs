//! What an exported name of a module leads to.
use crate::typescript::row_fetches::find::export_name;
use super::{Live, Want};
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Statement};

impl<'m, 'b> Live<'m, 'b> {
    pub(super) fn export(&mut self, name: &str, want: &Want) {
        let root = self.module.semantic.scoping().root_scope_id();
        let mut stars = Vec::new();
        for statement in &self.module.parsed.program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    let symbol = self.module.semantic.scoping().get_binding(root, name.into());
                    if let Some(symbol) = symbol.filter(|_| declares(&export.declaration, name)) {
                        return self.symbol(symbol, want);
                    }
                }
                Statement::ExportDefaultDeclaration(export) if name == "default" => {
                    return match &export.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                            self.function(function.span, &function.params, want);
                        }
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => self.regions.push((class.span, false)),
                        other => {
                            if let Some(expression) = other.as_expression() {
                                self.value(expression, want);
                            }
                        }
                    };
                }
                Statement::ExportNamedDeclaration(export) => {
                    let found = export.specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
                    if let Some(local) = found.and_then(|found| export_name(&found.local)) {
                        if let Some(symbol) = self.module.semantic.scoping().get_binding(root, local.into()) {
                            self.symbol(symbol, want);
                        }
                        return;
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let found = export.specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
                    if let (Some(local), Some(source)) =
                        (found.and_then(|found| export_name(&found.local)), export.source.value.as_str())
                    {
                        return self
                            .next
                            .push((source.to_string(), Want { name: Some(local.to_string()), ..want.clone() }));
                    }
                }
                Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                    stars.extend(export.source.value.as_str());
                }
                _ => {}
            }
        }
        if name != "default" {
            self.next.extend(stars.into_iter().map(|source| (source.to_string(), want.clone())));
        }
    }
}

fn declares(declaration: &Declaration, name: &str) -> bool {
    match declaration {
        Declaration::ClassDeclaration(class) => class.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::FunctionDeclaration(function) => function.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::VariableDeclaration(variables) => {
            variables.declarations.iter().any(|each| each.id.get_binding_identifiers().iter().any(|id| id.name == name))
        }
        _ => false,
    }
}
