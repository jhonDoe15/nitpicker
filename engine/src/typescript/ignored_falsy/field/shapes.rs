use super::built;
use super::limits::{decorated, is_zero, schema_fields};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression, ObjectExpression, PropertyKey, TSSignature, TSType};
use oxc_span::GetSpan;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Type {
    Flag,
    Number,
    Text,
    Other,
}

#[derive(Clone, Default, Debug)]
pub struct Decl {
    pub kind: Option<Type>,
    pub refuses_zero: bool,
    pub refuses_empty: bool,
    pub allows_zero: bool,
    pub shows_zero: bool,
    pub default: Option<String>,
}

pub type Shape = HashMap<String, Decl>;

#[derive(Default)]
pub struct Shapes {
    pub named: HashMap<String, Shape>,
    pub aliases: HashMap<String, String>,
    pub bases: HashMap<String, Vec<String>>,
    enums: HashMap<String, Type>,
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

impl Shapes {
    pub fn read(&mut self, nodes: &Nodes) {
        for node in nodes.semantic.nodes().iter() {
            if let AstKind::TSEnumDeclaration(found) = node.kind() {
                let text = nodes.text(found.span);
                let zero = text.contains("= 0") || !text.contains('=');
                let kind = if zero && !text.contains(['\'', '"']) {
                    Type::Number
                } else {
                    Type::Other
                };
                self.enums.insert(found.id.name.to_string(), kind);
            }
        }
        for node in nodes.semantic.nodes().iter() {
            match node.kind() {
                AstKind::Class(class) => {
                    let Some(id) = &class.id else { continue };
                    let fields = class.body.body.iter().filter_map(|element| match element {
                        oxc_ast::ast::ClassElement::PropertyDefinition(property) => {
                            let annotation = property.type_annotation.as_ref().map(|found| &found.type_annotation);
                            let mut decl = self.typed(annotation);
                            decorated(&mut decl, &property.decorators);
                            decl.shows_zero |= property.value.as_ref().is_some_and(is_zero);
                            Some((key_name(&property.key)?, decl))
                        }
                        _ => None,
                    });
                    let shape = fields.collect();
                    self.built(&id.name, &built::of_class(class), shape);
                }
                AstKind::TSInterfaceDeclaration(found) => {
                    let shape = self.members(&found.body.body);
                    self.built(&found.id.name, &built::of_interface(found), shape);
                }
                AstKind::TSTypeAliasDeclaration(found) => self.alias(nodes, found),
                AstKind::VariableDeclarator(declarator) => {
                    let name = declarator.id.get_binding_identifier();
                    if let (Some(name), Some(init)) = (name, declarator.init.as_ref()) {
                        self.value(name.name.as_str(), init);
                    }
                }
                _ => {}
            }
        }
    }

    fn alias(&mut self, nodes: &Nodes, found: &oxc_ast::ast::TSTypeAliasDeclaration) {
        let name = found.id.name.to_string();
        if let TSType::TSTypeLiteral(literal) = &found.type_annotation {
            let shape = self.members(&literal.members);
            self.named.insert(name, shape);
        } else if let Some(schema) = inferred(nodes.text(found.type_annotation.span())) {
            self.aliases.insert(name, schema);
        } else if let Some(base) = built::referred(&found.type_annotation) {
            self.built(&name, &[base], Shape::new());
        }
    }

    pub fn members(&self, members: &[TSSignature]) -> Shape {
        let found = members.iter().filter_map(|member| match member {
            TSSignature::TSPropertySignature(property) => {
                let annotation = property.type_annotation.as_ref().map(|found| &found.type_annotation);
                Some((key_name(&property.key)?, self.typed(annotation)))
            }
            _ => None,
        });
        found.collect()
    }

    fn typed(&self, annotation: Option<&TSType>) -> Decl {
        let annotation = annotation.map(|annotation| match annotation {
            TSType::TSUnionType(union) => {
                let mut given = union
                    .types
                    .iter()
                    .filter(|each| !matches!(each, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)));
                match (given.next(), given.next()) {
                    (Some(only), None) => only,
                    _ => annotation,
                }
            }
            other => other,
        });
        let kind = annotation.map(|annotation| match annotation {
            TSType::TSBooleanKeyword(_) => Type::Flag,
            TSType::TSNumberKeyword(_) => Type::Number,
            TSType::TSStringKeyword(_) => Type::Text,
            TSType::TSTypeReference(found) => match &found.type_name {
                oxc_ast::ast::TSTypeName::IdentifierReference(name) => {
                    self.enums.get(name.name.as_str()).copied().unwrap_or(Type::Other)
                }
                _ => Type::Other,
            },
            _ => Type::Other,
        });
        let shows_zero = matches!(annotation, Some(TSType::TSTypeReference(found))
            if matches!(&found.type_name, oxc_ast::ast::TSTypeName::IdentifierReference(name)
                if self.enums.get(name.name.as_str()) == Some(&Type::Number)));
        Decl {
            kind,
            shows_zero,
            ..Decl::default()
        }
    }

    fn value(&mut self, name: &str, init: &Expression) {
        let init = init.get_inner_expression();
        if let Some((base, added)) = built::chained(init) {
            let own =
                added
                    .iter()
                    .filter_map(|argument| argument.as_expression())
                    .filter_map(|argument| match argument.without_parentheses() {
                        Expression::ObjectExpression(object) => Some(schema_fields(object)),
                        _ => None,
                    });
            self.built(name, &[base], own.flatten().collect());
        }
        if let Some(object) = object_of(init) {
            let shape = schema_fields(object);
            self.named.insert(name.to_string(), shape);
        }
        if let Expression::CallExpression(call) = init
            && let Some(Argument::Identifier(schema)) = call.arguments.get(1)
            && let Some(shape) = self.named.get(schema.name.as_str())
        {
            self.named.insert(name.to_string(), shape.clone());
        }
    }
}

fn inferred(written: &str) -> Option<String> {
    let after = written.split_once("infer<typeof ")?.1;
    Some(after.split('>').next()?.trim().to_string())
}

fn object_of<'b>(expression: &'b Expression<'b>) -> Option<&'b ObjectExpression<'b>> {
    let (called, first) = match expression.without_parentheses() {
        Expression::CallExpression(call) => (&call.callee, call.arguments.first()),
        Expression::NewExpression(made) => (&made.callee, made.arguments.first()),
        _ => return None,
    };
    let name = match called.without_parentheses() {
        Expression::Identifier(name) => name.name.as_str(),
        Expression::StaticMemberExpression(member) => member.property.name.as_str(),
        _ => return None,
    };
    match first?.as_expression()?.without_parentheses() {
        Expression::ObjectExpression(object) if matches!(name, "object" | "Schema") => Some(object),
        _ => None,
    }
}

fn exported_model<'b>(expression: &'b Expression<'b>) -> Option<&'b Expression<'b>> {
    let Expression::CallExpression(call) = expression.without_parentheses() else {
        return None;
    };
    call.arguments.get(1)?.as_expression()
}

pub fn schema_shape(shapes: &Shapes, schema: &Expression) -> Option<Shape> {
    match schema.without_parentheses() {
        Expression::Identifier(name) => shapes.named.get(name.name.as_str()).cloned(),
        other => object_of(other).map(schema_fields),
    }
}

pub fn model_shape(shapes: &Shapes, expression: &Expression) -> Option<Shape> {
    let schema = exported_model(expression)?;
    let defines = matches!(expression.without_parentheses(), Expression::CallExpression(call)
        if matches!(call.callee.without_parentheses(), Expression::StaticMemberExpression(member)
            if member.property.name == "define"));
    match schema.without_parentheses() {
        Expression::ObjectExpression(object) if defines => Some(schema_fields(object)),
        other => schema_shape(shapes, other),
    }
}
