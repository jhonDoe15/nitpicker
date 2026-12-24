//! The function that a name exported by a module stands for, also through other modules.
use super::paths::module::{DEFAULT, Function, Module, WHOLE, key_name};
use super::paths::shape::property;
use super::read_module;
use crate::typescript::resolve::Modules;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Statement,
};
use std::path::{Path, PathBuf};

const MAX_MODULES: usize = 8;

/// A function of the project: its file, and where it starts there.
pub type Place = (PathBuf, u32);

enum Origin {
    Here(u32),
    /// The modules that may export the name, and what it is called there.
    Elsewhere(Vec<(String, String)>),
}

fn declares(declaration: &Declaration, name: &str) -> bool {
    match declaration {
        Declaration::FunctionDeclaration(function) => function.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::VariableDeclaration(variables) => variables
            .declarations
            .iter()
            .any(|declarator| matches!(&declarator.id, BindingPattern::BindingIdentifier(id) if id.name == name)),
        _ => false,
    }
}

/// A name of the module itself: a function declared there, or one that it imports.
fn local(module: &Module, name: &str) -> Option<Origin> {
    if let Some(function) = module.top_function(name) {
        return Some(Origin::Here(function.start()));
    }
    let scoping = module.semantic.scoping();
    let symbol = scoping.get_binding(scoping.root_scope_id(), name.into())?;
    module.imported_symbol(symbol).map(|found| Origin::Elsewhere(vec![found]))
}

fn assigned<'b>(module: &Module<'b>, value: &'b Expression<'b>) -> Option<Origin> {
    match value.get_inner_expression() {
        Expression::Identifier(identifier) => local(module, identifier.name.as_str()),
        _ => Function::written(value).map(|function| Origin::Here(function.start())),
    }
}

/// `module.exports = value` as `*`, `module.exports.name = value` and `exports.name = value` as the name.
fn common_export<'b>(statement: &'b Statement<'b>) -> Option<(&'b str, &'b Expression<'b>)> {
    let Statement::ExpressionStatement(statement) = statement else { return None };
    let Expression::AssignmentExpression(assignment) = &statement.expression else { return None };
    let AssignmentTarget::StaticMemberExpression(target) = &assignment.left else { return None };
    let name = target.property.name.as_str();
    let is_exports = match &target.object {
        Expression::Identifier(owner) if owner.name == "module" && name == "exports" => {
            return Some((WHOLE, &assignment.right));
        }
        Expression::Identifier(owner) => owner.name == "exports",
        Expression::StaticMemberExpression(owner) => {
            owner.property.name == "exports"
                && matches!(&owner.object, Expression::Identifier(root) if root.name == "module")
        }
        _ => false,
    };
    is_exports.then_some((name, &assignment.right))
}

fn from_common<'b>(module: &Module<'b>, statement: &'b Statement<'b>, name: &str) -> Option<Origin> {
    let (exported, value) = common_export(statement)?;
    if exported == name || (exported == WHOLE && name == DEFAULT) {
        return assigned(module, value);
    }
    match value.get_inner_expression() {
        Expression::ObjectExpression(fields) if exported == WHOLE => assigned(module, property(fields, name)?),
        _ => None,
    }
}

fn origin(module: &Module, name: &str) -> Option<Origin> {
    let mut stars = Vec::new();
    for statement in &module.parsed.program.body {
        let found = match statement {
            Statement::ExportDeclaration(export) if declares(&export.declaration, name) => local(module, name),
            Statement::ExportNamedDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named.and_then(|each| local(module, &each.local.name()))
            }
            Statement::ExportFromDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named
                    .zip(export.source.value.as_str())
                    .map(|(each, source)| Origin::Elsewhere(vec![(source.to_string(), each.local.name().to_string())]))
            }
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                stars.extend(export.source.value.as_str().map(|source| (source.to_string(), name.to_string())));
                None
            }
            Statement::ExportDefaultDeclaration(export) if name == DEFAULT => match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => Some(Origin::Here(function.span.start)),
                other => other.as_expression().and_then(|value| assigned(module, value)),
            },
            other => from_common(module, other, name),
        };
        if found.is_some() {
            return found;
        }
    }
    (!stars.is_empty()).then_some(Origin::Elsewhere(stars))
}

fn exported(file: &Path, name: &str, left: usize) -> Option<Place> {
    let name = if name == WHOLE { DEFAULT } else { name };
    match read_module(file, |module| origin(module, name))?? {
        Origin::Here(start) => Some((file.to_path_buf(), start)),
        Origin::Elsewhere(sources) => {
            let left = left.checked_sub(1)?;
            sources.iter().find_map(|(source, name)| followed(source, name, file, left))
        }
    }
}

fn followed(source: &str, name: &str, containing: &Path, left: usize) -> Option<Place> {
    exported(&Modules::shared().followed(source, containing)?, name, left)
}

/// The function `name` of the module that `source` stands for in the file `containing`.
pub fn function_from(source: &str, name: &str, containing: &Path) -> Option<Place> {
    followed(source, name, containing, MAX_MODULES)
}

/// The name of a function in its module, by where it starts.
pub fn name_at(module: &Module, start: u32) -> Option<String> {
    use oxc_ast::AstKind;
    module.semantic.nodes().iter().find_map(|node| {
        let function = Function::of(node.kind()).filter(|function| function.start() == start)?;
        if let Function::Plain(function) = function
            && let Some(id) = &function.id
        {
            return Some(id.name.to_string());
        }
        match module.kind(module.parent(node.id())) {
            AstKind::VariableDeclarator(declarator) => {
                declarator.id.get_binding_identifier().map(|id| id.name.to_string())
            }
            AstKind::MethodDefinition(method) => key_name(&method.key),
            AstKind::PropertyDefinition(property) => key_name(&property.key),
            _ => None,
        }
    })
}
