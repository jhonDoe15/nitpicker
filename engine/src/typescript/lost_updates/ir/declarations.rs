//! Functions, classes and what a module imports and exports.
use super::expressions::{key_name, node, unknown};
use super::statements::{pattern, statement, statements};
use super::{Class, Function, Import, Kind, Module, Node, Param, Property, Stmt, TypeName};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Declaration, Decorator, ExportDefaultDeclarationKind, FormalParameters,
    ImportDeclarationSpecifier, JSXAttributeItem, JSXAttributeValue, JSXChild, JSXElement, JSXExpression, Program,
    Statement, TSType, TSTypeAnnotation, TSTypeName,
};
use oxc_span::GetSpan;
use std::sync::Arc;

fn text(value: Option<&str>) -> String {
    value.unwrap_or_default().to_string()
}

fn type_name(name: &TSTypeName) -> String {
    match name {
        TSTypeName::IdentifierReference(identifier) => identifier.name.to_string(),
        TSTypeName::QualifiedName(qualified) => qualified.right.name.to_string(),
        TSTypeName::ThisExpression(_) => String::new(),
    }
}

fn type_of(annotation: Option<&TSTypeAnnotation>) -> TypeName {
    let Some(TSType::TSTypeReference(reference)) = annotation.map(|annotation| &annotation.type_annotation) else {
        return TypeName::default();
    };
    let argument = reference.type_arguments.as_ref().and_then(|list| list.params.first());
    let argument = match argument {
        Some(TSType::TSTypeReference(inner)) => Some(type_name(&inner.type_name)),
        _ => None,
    };
    TypeName {
        name: type_name(&reference.type_name),
        argument,
    }
}

fn decorators(list: &[Decorator]) -> Vec<Node> {
    list.iter().map(|decorator| node(&decorator.expression)).collect()
}

fn params(list: &FormalParameters) -> Vec<Param> {
    let each = list.items.iter().map(|param| Param {
        pattern: pattern(&param.pattern),
        of: type_of(param.type_annotation.as_deref()),
        decorators: decorators(&param.decorators),
        is_property: param.accessibility.is_some() || param.readonly,
    });
    each.collect()
}

pub fn arrow(arrow: &ArrowFunctionExpression) -> Arc<Function> {
    let body = match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => statements(&body.statements),
        other => vec![Stmt::Return(other.as_expression().map(node))],
    };
    Arc::new(Function {
        name: String::new(),
        params: params(&arrow.params),
        body,
        decorators: Vec::new(),
    })
}

pub fn function(function: &oxc_ast::ast::Function, name: &str) -> Arc<Function> {
    Arc::new(Function {
        name: name.to_string(),
        params: params(&function.params),
        body: function
            .body
            .as_ref()
            .map(|body| statements(&body.statements))
            .unwrap_or_default(),
        decorators: Vec::new(),
    })
}

pub fn class(class: &oxc_ast::ast::Class) -> Arc<Class> {
    use oxc_ast::ast::ClassElement;
    let parent = class
        .heritage
        .as_ref()
        .and_then(|parent| match node(&parent.expression).kind {
            Kind::Name(name) => Some(name),
            _ => None,
        });
    let (mut properties, mut methods) = (Vec::new(), Vec::new());
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(method) => {
                let name = key_name(&method.key).unwrap_or_default();
                let mut found = function(&method.value, &name);
                if let Some(found) = Arc::get_mut(&mut found) {
                    found.decorators = decorators(&method.decorators);
                }
                methods.push(found);
            }
            ClassElement::PropertyDefinition(property) => properties.push(Property {
                name: key_name(&property.key).unwrap_or_default(),
                of: type_of(property.type_annotation.as_deref()),
                decorators: decorators(&property.decorators),
                value: property.value.as_ref().map(node),
            }),
            _ => {}
        }
    }
    Arc::new(Class {
        name: class.id.as_ref().map(|id| id.name.to_string()).unwrap_or_default(),
        parent,
        properties,
        methods,
    })
}

/// The functions a piece of markup hands to the browser.
pub fn handlers(element: &JSXElement) -> Vec<Node> {
    let mut found = Vec::new();
    for attribute in &element.opening_element.attributes {
        if let JSXAttributeItem::Attribute(attribute) = attribute
            && let Some(JSXAttributeValue::ExpressionContainer(container)) = &attribute.value
            && let Some(expression) = container.expression.as_expression()
        {
            found.push(node(expression));
        }
    }
    found.extend(children(&element.children));
    found
}

pub fn children(list: &[JSXChild]) -> Vec<Node> {
    let each = list.iter().filter_map(|child| match child {
        JSXChild::Element(element) => Some(Node {
            at: element.span.start,
            kind: Kind::Many(handlers(element)),
        }),
        JSXChild::ExpressionContainer(container) => match &container.expression {
            JSXExpression::EmptyExpression(_) => None,
            other => Some(other.as_expression().map_or_else(|| unknown(other.span().start), node)),
        },
        _ => None,
    });
    each.collect()
}

fn declared_names(declaration: &Declaration, found: &mut Module) {
    let from = found.body.len();
    match declaration {
        Declaration::VariableDeclaration(variables) => {
            super::statements::variables(variables, &mut found.body);
        }
        Declaration::FunctionDeclaration(item) => {
            if let Some(id) = &item.id {
                let name = id.name.to_string();
                let item = function(item, &name);
                found.body.push(Stmt::Function(name, item));
            }
        }
        Declaration::ClassDeclaration(item) => found.body.push(Stmt::Class(class(item))),
        _ => {}
    }
    let mut names = Vec::new();
    for each in &found.body[from..] {
        match each {
            Stmt::Let(pattern, _) => bound(pattern, &mut names),
            Stmt::Function(name, _) => names.push(name.clone()),
            Stmt::Class(class) => names.push(class.name.clone()),
            _ => {}
        }
    }
    found.exports.extend(names.into_iter().map(|name| (name.clone(), name)));
}

fn bound(pattern: &super::Pattern, found: &mut Vec<String>) {
    match pattern {
        super::Pattern::Name(name) => found.push(name.clone()),
        super::Pattern::Object(fields, rest) => {
            fields.iter().for_each(|(_, inner)| bound(inner, found));
            found.extend(rest.clone());
        }
        super::Pattern::Array(items) => items.iter().flatten().for_each(|inner| bound(inner, found)),
    }
}

fn default_export(kind: &ExportDefaultDeclarationKind, found: &mut Module) {
    let name = "default".to_string();
    match kind {
        ExportDefaultDeclarationKind::FunctionDeclaration(item) => {
            let local = item.id.as_ref().map_or_else(|| name.clone(), |id| id.name.to_string());
            let item = function(item, &local);
            found.body.push(Stmt::Function(local.clone(), item));
            found.exports.push((name, local));
        }
        ExportDefaultDeclarationKind::ClassDeclaration(item) => {
            let item = class(item);
            found.exports.push((name, item.name.clone()));
            found.body.push(Stmt::Class(item));
        }
        other => {
            let Some(expression) = other.as_expression() else {
                return;
            };
            let value = node(expression);
            if let Kind::Name(local) = &value.kind {
                found.exports.push((name, local.clone()));
                return;
            }
            found
                .body
                .push(Stmt::Let(super::Pattern::Name(name.clone()), Some(value)));
            found.exports.push((name.clone(), name));
        }
    }
}

pub fn module(program: &Program) -> Module {
    let mut found = Module::default();
    for each in &program.body {
        match each {
            Statement::ImportDeclaration(import) => {
                let source = text(import.source.value.as_str());
                for specifier in import.specifiers.iter().flatten() {
                    let (local, name) = match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(one) => {
                            (one.local.name.to_string(), Some(one.imported.name().to_string()))
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(one) => {
                            (one.local.name.to_string(), Some("default".to_string()))
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(one) => (one.local.name.to_string(), None),
                    };
                    found.imports.push(Import {
                        local,
                        source: source.clone(),
                        name,
                    });
                }
            }
            Statement::ExportDeclaration(export) => declared_names(&export.declaration, &mut found),
            Statement::ExportNamedDeclaration(export) => {
                for one in &export.specifiers {
                    let exported = one.exported.name().to_string();
                    let local = one.local.name().to_string();
                    found.exports.push((exported, local));
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let source = text(export.source.value.as_str());
                for one in &export.specifiers {
                    let exported = one.exported.name().to_string();
                    let local = one.local.name().to_string();
                    found.re_exports.push((Some(exported), Some(local), source.clone()));
                }
            }
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                found.re_exports.push((None, None, text(export.source.value.as_str())));
            }
            Statement::ExportDefaultDeclaration(export) => default_export(&export.declaration, &mut found),
            other => statement(other, &mut found.body),
        }
    }
    found
}
