//! The function that a name exported by a module stands for, also through other modules.
use super::paths::module::{DEFAULT, Function, Module, WHOLE, is_named, key_name, required};
use super::paths::shape::property;
use super::read_module;
use crate::typescript::resolve::Modules;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Class, ClassElement, Declaration, ExportDefaultDeclarationKind, Expression,
    Statement,
};
use oxc_semantic::{NodeId, SymbolId};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_MODULES: usize = 8;
/// How many names of one module may stand between a call and the function.
const MAX_STEPS: usize = 16;

/// A function of the project: its file, and where it starts there.
pub type Place = (PathBuf, u32);

enum Origin {
    Here(u32),
    /// The modules that may export the name, what it is called there, and the method of it.
    Elsewhere(Vec<(String, String)>, Option<String>),
}

fn elsewhere(source: &str, name: impl ToString, member: Option<&str>) -> Origin {
    Origin::Elsewhere(vec![(source.to_string(), name.to_string())], member.map(String::from))
}

fn declares(declaration: &Declaration, name: &str) -> bool {
    match declaration {
        Declaration::FunctionDeclaration(function) => function.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::ClassDeclaration(class) => class.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::VariableDeclaration(variables) => variables
            .declarations
            .iter()
            .any(|declarator| matches!(&declarator.id, BindingPattern::BindingIdentifier(id) if id.name == name)),
        _ => false,
    }
}

/// What a name of the module, or its method `member`, stands for.
fn named(module: &Module, symbol: SymbolId, member: Option<&str>, left: usize) -> Option<Origin> {
    let left = left.checked_sub(1)?;
    if let Some(found) = module.imported_symbol(symbol) {
        return Some(Origin::Elsewhere(vec![found], member.map(String::from)));
    }
    match (module.declaration(symbol), member) {
        (AstKind::Function(function), None) => Some(Origin::Here(function.span.start)),
        (AstKind::Class(class), Some(member)) => method(module, class, member, left),
        (AstKind::VariableDeclarator(declarator), _) => {
            declarator.id.get_binding_identifier()?;
            origin_within(module, declarator.init.as_ref()?, member, left)
        }
        _ => None,
    }
}

/// The method of a class, or of the class that it extends.
fn method(module: &Module, class: &Class, member: &str, left: usize) -> Option<Origin> {
    let own = class.body.body.iter().find_map(|element| match element {
        ClassElement::MethodDefinition(method) if method.value.body.is_some() && is_named(&method.key, member) => {
            Some(method.value.span.start)
        }
        ClassElement::PropertyDefinition(field) if is_named(&field.key, member) => {
            field.value.as_ref().and_then(Function::written).map(Function::start)
        }
        _ => None,
    });
    own.map(Origin::Here)
        .or_else(|| origin_within(module, &class.heritage.as_ref()?.expression, Some(member), left))
}

fn origin_within(module: &Module, value: &Expression, member: Option<&str>, left: usize) -> Option<Origin> {
    let left = left.checked_sub(1)?;
    match (value.get_inner_expression(), member) {
        (Expression::Identifier(name), _) => named(module, module.symbol(name)?, member, left),
        (Expression::FunctionExpression(function), None) => Some(Origin::Here(function.span.start)),
        (Expression::ArrowFunctionExpression(arrow), None) => Some(Origin::Here(arrow.span.start)),
        (Expression::ThisExpression(this), Some(member)) => {
            method(module, module.class_around(this.node_id.get())?, member, left)
        }
        (Expression::ClassExpression(class), Some(member)) => method(module, class, member, left),
        (Expression::NewExpression(new), Some(_)) => origin_within(module, &new.callee, member, left),
        (Expression::ObjectExpression(fields), Some(member)) => {
            origin_within(module, property(fields, member)?, None, left)
        }
        (Expression::StaticMemberExpression(inner), None) => {
            origin_within(module, &inner.object, Some(inner.property.name.as_str()), left)
        }
        _ => required(value).map(|source| elsewhere(&source, WHOLE, member)),
    }
}

fn local(module: &Module, name: &str, member: Option<&str>) -> Option<Origin> {
    let scoping = module.semantic.scoping();
    named(
        module,
        scoping.get_binding(scoping.root_scope_id(), name.into())?,
        member,
        MAX_STEPS,
    )
}

/// `module.exports = value` as `*`, `module.exports.name = value` and `exports.name = value` as the name.
pub fn common_export<'b>(statement: &'b Statement<'b>) -> Option<(&'b str, &'b Expression<'b>)> {
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(assignment) = &statement.expression else {
        return None;
    };
    let AssignmentTarget::StaticMemberExpression(target) = &assignment.left else {
        return None;
    };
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

fn from_common<'b>(
    module: &Module<'b>,
    statement: &'b Statement<'b>,
    name: &str,
    member: Option<&str>,
) -> Option<Origin> {
    let (exported, value) = common_export(statement)?;
    if exported == name || (exported == WHOLE && name == DEFAULT) {
        return origin_within(module, value, member, MAX_STEPS);
    }
    match value.get_inner_expression() {
        Expression::ObjectExpression(fields) if exported == WHOLE => {
            origin_within(module, property(fields, name)?, member, MAX_STEPS)
        }
        _ => None,
    }
}

fn origin(module: &Module, name: &str, member: Option<&str>) -> Option<Origin> {
    let mut stars = Vec::new();
    for statement in &module.parsed.program.body {
        let found = match statement {
            Statement::ExportDeclaration(export) if declares(&export.declaration, name) => local(module, name, member),
            Statement::ExportNamedDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named.and_then(|each| local(module, &each.local.name(), member))
            }
            Statement::ExportFromDeclaration(export) => {
                let named = export.specifiers.iter().find(|each| each.exported.name() == name);
                named
                    .zip(export.source.value.as_str())
                    .map(|(each, source)| elsewhere(source, each.local.name(), member))
            }
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                stars.extend(
                    export
                        .source
                        .value
                        .as_str()
                        .map(|source| (source.to_string(), name.to_string())),
                );
                None
            }
            Statement::ExportAllDeclaration(export) => {
                let is_named = export.exported.as_ref().is_some_and(|exported| exported.name() == name);
                let source = export.source.value.as_str().filter(|_| is_named);
                source.map(|source| elsewhere(source, WHOLE, member))
            }
            Statement::ExportDefaultDeclaration(export) if name == DEFAULT => match (&export.declaration, member) {
                (ExportDefaultDeclarationKind::FunctionDeclaration(function), None) => {
                    Some(Origin::Here(function.span.start))
                }
                (ExportDefaultDeclarationKind::ClassDeclaration(class), Some(member)) => {
                    method(module, class, member, MAX_STEPS)
                }
                (other, _) => other
                    .as_expression()
                    .and_then(|value| origin_within(module, value, member, MAX_STEPS)),
            },
            other => from_common(module, other, name, member),
        };
        if found.is_some() {
            return found;
        }
    }
    (!stars.is_empty()).then(|| Origin::Elsewhere(stars, member.map(String::from)))
}

fn exported(file: &Path, name: &str, member: Option<&str>, left: usize) -> Option<Place> {
    let is_whole = name == WHOLE;
    let found = read_module(file, |module| {
        let direct = || origin(module, if is_whole { DEFAULT } else { name }, member);
        let of_module = || origin(module, member?, None);
        match name {
            WHOLE => of_module().or_else(direct),
            DEFAULT => direct().or_else(of_module),
            _ => direct(),
        }
    })?;
    match found? {
        Origin::Here(start) => Some((file.to_path_buf(), start)),
        Origin::Elsewhere(sources, member) => {
            let left = left.checked_sub(1)?;
            sources
                .iter()
                .find_map(|(source, name)| followed(source, name, member.as_deref(), file, left))
        }
    }
}

fn followed(source: &str, name: &str, member: Option<&str>, containing: &Path, left: usize) -> Option<Place> {
    exported(&Modules::shared().followed(source, containing)?, name, member, left)
}

/// A name that a module exports, and the method of it.
type Asked = (PathBuf, String, Option<String>);

/// The functions that names of other modules were found to stand for, so that each module is read once for a name.
#[derive(Default)]
pub struct Exports {
    known: Mutex<HashMap<Asked, Option<Place>>>,
}

impl Exports {
    fn found(&self, source: &str, name: &str, member: Option<&str>, containing: &Path) -> Option<Place> {
        let file = Modules::shared().followed(source, containing)?;
        let asked = (file, name.to_string(), member.map(String::from));
        let known = self.known.lock().ok().and_then(|known| known.get(&asked).cloned());
        known.unwrap_or_else(|| {
            let found = exported(&asked.0, name, member, MAX_MODULES);
            if let Ok(mut known) = self.known.lock() {
                known.insert(asked, found.clone());
            }
            found
        })
    }

    /// The function that a value of the module, or its method `member`, stands for, also through other modules.
    pub fn function_of(&self, module: &Module, value: &Expression, member: Option<&str>) -> Option<Place> {
        match origin_within(module, value, member, MAX_STEPS)? {
            Origin::Here(start) => Some((module.file.clone(), start)),
            Origin::Elsewhere(sources, member) => sources
                .iter()
                .find_map(|(source, name)| self.found(source, name, member.as_deref(), &module.file)),
        }
    }
}

fn class_name(module: &Module, id: NodeId) -> Option<String> {
    module.class_around(id)?.id.as_ref().map(|id| id.name.to_string())
}

/// The name of a function in its module, by where it starts; that of its class for a constructor.
pub fn name_at(module: &Module, start: u32) -> Option<String> {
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
            AstKind::MethodDefinition(method) if method.kind.is_constructor() => class_name(module, node.id()),
            AstKind::MethodDefinition(method) => key_name(&method.key),
            AstKind::PropertyDefinition(property) => key_name(&property.key),
            AstKind::ObjectProperty(property) => key_name(&property.key),
            _ => None,
        }
    })
}
