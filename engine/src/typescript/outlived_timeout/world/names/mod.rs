//! What an expression stands for, followed through variables, imports and exports of the project.
mod exports;
mod selected;

use super::World;
use super::at::{At, File, Name};
use crate::typescript::resolve::Modules;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, ModuleExportName};
use oxc_syntax::operator::AssignmentOperator;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value<'w> {
    /// Code of the project: a function, a class, a literal, or an expression that leads no further.
    Code(At<'w>),
    /// `path` of a package, such as `Pool` of `pg`. The default export is `default`, all of the package is empty.
    Package {
        package: String,
        path: String,
    },
    /// A parameter of a function, and the names read from it.
    Parameter {
        parameter: At<'w>,
        path: Vec<String>,
    },
    /// A name that the platform provides.
    Global(String),
    Unknown,
}

impl std::fmt::Debug for At<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.text())
    }
}

pub fn exported<'n>(name: &'n ModuleExportName) -> &'n str {
    match name {
        ModuleExportName::IdentifierName(it) => it.name.as_str(),
        ModuleExportName::IdentifierReference(it) => it.name.as_str(),
        ModuleExportName::StringLiteral(it) => it.value.as_str().unwrap_or_default(),
    }
}

/// The names that lead to a variable inside a pattern: `data`, `id` for `id` of `{ data: { id } }`.
fn steps(pattern: &BindingPattern, wanted: Name, found: &mut Vec<String>) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(it) => it.symbol_id.get() == Some(wanted.symbol),
        BindingPattern::ObjectPattern(it) => it.properties.iter().any(|property| {
            found.push(
                property
                    .key
                    .static_name()
                    .map_or_else(|| "?".to_string(), |name| name.display().to_string()),
            );
            steps(&property.value, wanted, found) || found.pop().is_none()
        }),
        BindingPattern::ArrayPattern(it) => it.elements.iter().enumerate().any(|(index, element)| {
            found.push(index.to_string());
            element.as_ref().is_some_and(|element| steps(element, wanted, found)) || found.pop().is_none()
        }),
        BindingPattern::AssignmentPattern(it) => steps(&it.left, wanted, found),
    }
}

impl<'w> World<'w> {
    pub fn value(&self, at: At<'w>) -> Value<'w> {
        let at = at.awaited();
        if let Some(known) = self.values.borrow().get(&at.key()) {
            return known.clone();
        }
        if !self.step(1) {
            return Value::Unknown;
        }
        self.values.borrow_mut().insert(at.key(), Value::Code(at));
        let found = self.valued(at);
        self.values.borrow_mut().insert(at.key(), found.clone());
        found
    }

    fn valued(&self, at: At<'w>) -> Value<'w> {
        match at.kind() {
            AstKind::IdentifierReference(it) => match at.name() {
                Some(name) => self.of_name(name).unwrap_or(Value::Code(at)),
                None => Value::Global(it.name.to_string()),
            },
            AstKind::CallExpression(it) if it.callee.is_specific_id("require") => {
                let source = at.argument(0).and_then(|source| self.string(source));
                source.map_or(Value::Unknown, |source| self.module(at.file, &source))
            }
            _ => match at.member() {
                Some((object, name)) => self.selected(object, name).unwrap_or(Value::Code(at)),
                None => Value::Code(at),
            },
        }
    }

    /// Everything a module exports, under one name.
    pub fn module(&self, file: &'w File<'w>, source: &str) -> Value<'w> {
        let followed = Modules::shared().followed(source, &file.path);
        match followed.or_else(|| self.index.workspace.file(source)) {
            Some(path) => self
                .file(&path)
                .map_or(Value::Unknown, |file| Value::Code(self.whole(file))),
            None => Value::Package {
                package: source.to_string(),
                path: String::new(),
            },
        }
    }

    pub fn whole(&self, file: &'w File<'w>) -> At<'w> {
        At {
            file,
            id: file.parsed.program.node_id(),
        }
    }

    pub fn imported(&self, file: &'w File<'w>, source: &str, name: &str) -> Value<'w> {
        match self.module(file, source) {
            Value::Code(module) => self.exported(module.file, name).unwrap_or(Value::Unknown),
            Value::Package { package, .. } => Value::Package {
                package,
                path: name.to_string(),
            },
            other => other,
        }
    }

    /// What a variable holds. A variable that is set more than once holds nothing certain.
    pub fn of_name(&self, name: Name<'w>) -> Option<Value<'w>> {
        let declaration = name.declaration();
        match declaration.kind() {
            AstKind::VariableDeclarator(it) => {
                let mut path = Vec::new();
                steps(&it.id, name, &mut path);
                let first = it
                    .init
                    .as_ref()
                    .map(|init| declaration.to(init))
                    .filter(|_| !name.is_mutated());
                let value = self.value(first.or_else(|| self.only_assigned(name))?);
                path.iter().try_fold(value, |value, step| self.step_into(value, step))
            }
            AstKind::FormalParameter(it) => {
                let mut path = Vec::new();
                steps(&it.pattern, name, &mut path);
                Some(Value::Parameter {
                    parameter: declaration,
                    path,
                })
            }
            AstKind::ImportSpecifier(it) => Some(self.of_import(declaration, exported(&it.imported))),
            AstKind::ImportDefaultSpecifier(_) => Some(self.of_import(declaration, "default")),
            AstKind::ImportNamespaceSpecifier(_) => Some(self.of_import(declaration, "")),
            AstKind::Function(_) | AstKind::Class(_) => Some(Value::Code(declaration)),
            _ => None,
        }
    }

    fn of_import(&self, specifier: At<'w>, name: &str) -> Value<'w> {
        let AstKind::ImportDeclaration(it) = specifier.parent().kind() else {
            return Value::Unknown;
        };
        let source = it.source.value.as_str().unwrap_or_default();
        match name {
            "" => self.module(specifier.file, source),
            name => self.imported(specifier.file, source, name),
        }
    }

    /// The value of `let name;` that is set in one place only.
    pub fn only_assigned(&self, name: Name<'w>) -> Option<At<'w>> {
        let AstKind::VariableDeclarator(it) = name.declaration().kind() else {
            return None;
        };
        let mut set = name.uses().into_iter().filter_map(|used| match used.parent().kind() {
            AstKind::AssignmentExpression(it) if it.left.node_id() == used.id => {
                Some((it.operator == AssignmentOperator::Assign).then(|| used.to(&it.right)))
            }
            AstKind::UpdateExpression(_) => Some(None),
            _ => None,
        });
        let first = set.next()??;
        (set.next().is_none()
            && it
                .init
                .as_ref()
                .is_none_or(oxc_ast::ast::Expression::is_null_or_undefined))
        .then_some(first)
    }
    pub fn package(&self, at: At<'w>) -> Option<(String, String)> {
        match self.value(at) {
            Value::Package { package, path } => Some((package, path)),
            _ => None,
        }
    }
}
