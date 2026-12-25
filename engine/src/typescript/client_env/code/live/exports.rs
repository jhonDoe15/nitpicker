//! What an exported name of a module leads to.
use super::{Live, Want};
use crate::typescript::row_fetches::find::export_name;
use oxc_ast::ast::{AssignmentTarget, Declaration, ExportDefaultDeclarationKind, Expression, Statement};

impl<'m, 'b> Live<'m, 'b> {
    pub(super) fn export(&mut self, name: &str, want: &Want) {
        let root = self.module.semantic.scoping().root_scope_id();
        let mut stars = Vec::new();
        for statement in &self.module.parsed.program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    let symbol = self.module.semantic.scoping().get_binding(root, name.into());
                    if let Some(symbol) = symbol.filter(|_| declares(&export.declaration, name)) {
                        self.is_used = true;
                        return self.symbol(symbol, want);
                    }
                }
                Statement::ExportDefaultDeclaration(export) if name == "default" => {
                    self.is_used = true;
                    return match &export.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                            self.function(function.span, &function.params, want);
                            if let Some(id) = &function.id {
                                self.initial_props(&id.name, want);
                            }
                        }
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => self.class(class, want),
                        other => {
                            if let Some(expression) = other.as_expression() {
                                self.value(expression, want);
                                if let Expression::Identifier(identifier) = expression {
                                    self.initial_props(&identifier.name, want);
                                }
                            }
                        }
                    };
                }
                Statement::ExportNamedDeclaration(export) => {
                    let found = export
                        .specifiers
                        .iter()
                        .find(|each| export_name(&each.exported) == Some(name));
                    if let Some(local) = found.and_then(|found| export_name(&found.local)) {
                        if let Some(symbol) = self.module.semantic.scoping().get_binding(root, local.into()) {
                            self.is_used |= !self.module.is_import(symbol);
                            self.symbol(symbol, want);
                        }
                        return;
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let found = export
                        .specifiers
                        .iter()
                        .find(|each| export_name(&each.exported) == Some(name));
                    if let (Some(local), Some(source)) = (
                        found.and_then(|found| export_name(&found.local)),
                        export.source.value.as_str(),
                    ) {
                        let want = Want {
                            name: Some(local.to_string()),
                            ..want.clone()
                        };
                        return self.next.push((source.to_string(), want));
                    }
                }
                Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                    stars.extend(export.source.value.as_str());
                }
                _ => {}
            }
        }
        if name != "default" {
            self.next
                .extend(stars.into_iter().map(|source| (source.to_string(), want.clone())));
        }
    }

    /// `Page.getInitialProps = ...`, which the browser runs on every visit after the first.
    fn initial_props(&mut self, page: &str, want: &Want) {
        for statement in &self.module.parsed.program.body {
            let Statement::ExpressionStatement(plain) = statement else {
                continue;
            };
            let Expression::AssignmentExpression(write) = &plain.expression else {
                continue;
            };
            let AssignmentTarget::StaticMemberExpression(member) = &write.left else {
                continue;
            };
            let is_page = matches!(&member.object, Expression::Identifier(object) if object.name == page);
            if is_page && member.property.name == "getInitialProps" {
                self.value(&write.right, want);
            }
        }
    }
}

fn declares(declaration: &Declaration, name: &str) -> bool {
    match declaration {
        Declaration::ClassDeclaration(class) => class.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::FunctionDeclaration(function) => function.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::VariableDeclaration(variables) => variables
            .declarations
            .iter()
            .any(|each| each.id.get_binding_identifiers().iter().any(|id| id.name == name)),
        _ => false,
    }
}
