//! What a module of the project exports under a name.
use super::{Value, exported};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, File};
use oxc_ast::AstKind;
use oxc_ast::ast::{Declaration, ExportDefaultDeclarationKind, ExportSpecifier, ModuleExportName, Statement};

impl<'w> World<'w> {
    pub fn exported(&self, file: &'w File<'w>, name: &str) -> Option<Value<'w>> {
        let key = (file.number, name.to_string());
        if let Some(known) = self.exports.borrow().get(&key) {
            return known.clone();
        }
        self.exports.borrow_mut().insert(key.clone(), None);
        let found = self.find_export(file, name);
        self.exports.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_export(&self, file: &'w File<'w>, name: &str) -> Option<Value<'w>> {
        let whole = self.whole(file);
        let body = &file.parsed.program.body;
        let listed = |specifiers: &'w [ExportSpecifier<'w>]| {
            specifiers
                .iter()
                .find(|specifier| exported(&specifier.exported) == name)
                .map(|specifier| &specifier.local)
        };
        let named = body
            .iter()
            .filter(|_| self.step(1))
            .find_map(|statement| match statement {
                Statement::ExportDeclaration(it) => self.declared(whole, &it.declaration, name),
                Statement::ExportNamedDeclaration(it) => match listed(&it.specifiers)? {
                    ModuleExportName::IdentifierReference(local) => Some(self.value(whole.to(local))),
                    _ => None,
                },
                Statement::ExportFromDeclaration(it) => {
                    let local = listed(&it.specifiers)?;
                    Some(self.imported(file, it.source.value.as_str()?, exported(local)))
                }
                Statement::ExportDefaultDeclaration(it) if name == "default" => match &it.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(it) => Some(Value::Code(whole.to(&**it))),
                    ExportDefaultDeclarationKind::ClassDeclaration(it) => Some(Value::Code(whole.to(&**it))),
                    other => other.as_expression().map(|value| self.value(whole.to(value))),
                },
                _ => None,
            });
        named.or_else(|| self.common(whole, name)).or_else(|| {
            body.iter().find_map(|statement| match statement {
                Statement::ExportAllDeclaration(it) if it.exported.is_none() && name != "default" => {
                    match self.module(file, it.source.value.as_str()?) {
                        Value::Code(module) => self.exported(module.file, name),
                        _ => None,
                    }
                }
                Statement::ExportAllDeclaration(it)
                    if it.exported.as_ref().is_some_and(|all| exported(all) == name) =>
                {
                    Some(self.module(file, it.source.value.as_str()?))
                }
                _ => None,
            })
        })
    }

    fn declared(&self, whole: At<'w>, declaration: &'w Declaration<'w>, name: &str) -> Option<Value<'w>> {
        let local = match declaration {
            Declaration::VariableDeclaration(it) => it
                .declarations
                .iter()
                .flat_map(|one| one.id.get_binding_identifiers())
                .find(|id| id.name == name),
            Declaration::FunctionDeclaration(it) => it.id.as_ref().filter(|id| id.name == name),
            Declaration::ClassDeclaration(it) => it.id.as_ref().filter(|id| id.name == name),
            _ => None,
        }?;
        self.of_name(whole.to(local).name()?)
    }

    /// `exports.name = ..`, `module.exports.name = ..` and `module.exports = { name }`.
    fn common(&self, whole: At<'w>, name: &str) -> Option<Value<'w>> {
        whole.file.parsed.program.body.iter().find_map(|statement| {
            let Statement::ExpressionStatement(statement) = statement else {
                return None;
            };
            let set = whole.to(&statement.expression).bare();
            let AstKind::AssignmentExpression(it) = set.kind() else {
                return None;
            };
            let (object, member) = set.to(&it.left).member()?;
            match (object.text(), member) {
                ("exports" | "module.exports", member) if member == name => Some(self.value(set.to(&it.right))),
                ("module", "exports") if name == "default" => Some(self.value(set.to(&it.right))),
                ("module", "exports") => self.step_into(self.value(set.to(&it.right)), name),
                _ => None,
            }
        })
    }
}
