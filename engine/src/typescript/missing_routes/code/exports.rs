use super::Expr;
use super::lower::Lowering;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, Expression, ModuleExportName, Program, Statement};

impl<'b> Lowering<'b> {
    pub(super) fn exports(&mut self, program: &'b Program<'b>) {
        for statement in &program.body {
            self.export(statement);
        }
        let writes = std::mem::take(&mut self.module.writes);
        for (object, property, value) in &writes {
            let whole = matches!(object, Expr::Global(name) if name == "module") && property == "exports";
            let named = matches!(object, Expr::Global(name) if name == "exports")
                || matches!(object, Expr::Member(of, last)
                    if matches!(&**of, Expr::Global(name) if name == "module") && last == "exports");
            if whole || named {
                let name = if whole { "default".to_string() } else { property.clone() };
                self.module.is_common_js = true;
                self.module.exports.push((name, value.clone()));
            }
        }
        self.module.writes = writes;
    }

    fn export(&mut self, statement: &'b Statement<'b>) {
        match statement {
            Statement::ExportDeclaration(export) => self.declaration(&export.declaration),
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                for each in export.specifiers.iter().filter(|each| !each.export_kind.is_type()) {
                    let ModuleExportName::IdentifierReference(local) = &each.local else {
                        continue;
                    };
                    let value = self.identifier(local);
                    self.module.exports.push((each.exported.name().to_string(), value));
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                let Some(source) = export.source.value.as_str() else {
                    return;
                };
                for each in export.specifiers.iter().filter(|each| !each.export_kind.is_type()) {
                    let value = Expr::Import(source.to_string(), each.local.name().to_string());
                    self.module.exports.push((each.exported.name().to_string(), value));
                }
            }
            Statement::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                let Some(source) = export.source.value.as_str() else {
                    return;
                };
                match &export.exported {
                    Some(name) => {
                        let value = Expr::Import(source.to_string(), "*".to_string());
                        self.module.exports.push((name.name().to_string(), value));
                    }
                    None => self.module.stars.push(source.to_string()),
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                let value = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => self.function_at(function.span),
                    other => other
                        .as_expression()
                        .map_or(Expr::Unknown, |value: &Expression| self.expression(value)),
                };
                self.module.exports.push(("default".to_string(), value));
            }
            Statement::TSExportAssignment(export) => {
                let value = self.expression(&export.expression);
                self.module.is_common_js = true;
                self.module.exports.push(("default".to_string(), value));
            }
            _ => {}
        }
    }

    fn declaration(&mut self, declaration: &'b Declaration<'b>) {
        match declaration {
            Declaration::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    for name in declarator.id.get_binding_identifiers() {
                        let Some(symbol) = name.symbol_id.get() else { continue };
                        let value = self.symbol(symbol);
                        self.module.exports.push((name.name.to_string(), value));
                    }
                }
            }
            Declaration::FunctionDeclaration(function) => {
                let value = self.function_at(function.span);
                if let Some(name) = &function.id {
                    self.module.exports.push((name.name.to_string(), value));
                }
            }
            _ => {}
        }
    }
}
