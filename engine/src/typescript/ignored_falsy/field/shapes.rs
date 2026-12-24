use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, Decorator, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey, TSSignature, TSType,
};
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
    pub default: Option<String>,
}

pub type Shape = HashMap<String, Decl>;

#[derive(Default)]
pub struct Shapes {
    pub named: HashMap<String, Shape>,
    pub aliases: HashMap<String, String>,
    enums: HashMap<String, Type>,
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

fn limit(decl: &mut Decl, name: &str, value: Option<f64>) {
    match name {
        "positive" | "IsPositive" => decl.refuses_zero = true,
        "nonnegative" => decl.allows_zero = true,
        "min" | "Min" => match value {
            Some(value) if value >= 1.0 => {
                decl.refuses_zero = true;
                decl.refuses_empty = true;
            }
            Some(0.0) => decl.allows_zero = true,
            _ => {}
        },
        "IsNotEmpty" => decl.refuses_empty = true,
        _ => {}
    }
}

fn number(expression: Option<&Expression>) -> Option<f64> {
    match expression?.without_parentheses() {
        Expression::NumericLiteral(literal) => Some(literal.value),
        _ => None,
    }
}

impl Shapes {
    pub fn read(&mut self, nodes: &Nodes) {
        for node in nodes.semantic.nodes().iter() {
            if let AstKind::TSEnumDeclaration(found) = node.kind() {
                let text = nodes.text(found.span);
                let zero = text.contains("= 0") || !text.contains('=');
                let kind = if zero && !text.contains(['\'', '"']) { Type::Number } else { Type::Other };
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
                            Some((key_name(&property.key)?, decl))
                        }
                        _ => None,
                    });
                    let shape = fields.collect();
                    self.named.insert(id.name.to_string(), shape);
                }
                AstKind::TSInterfaceDeclaration(found) => {
                    let shape = self.members(&found.body.body);
                    self.named.insert(found.id.name.to_string(), shape);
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
        Decl { kind, ..Decl::default() }
    }

    fn value(&mut self, name: &str, init: &Expression) {
        let init = init.get_inner_expression();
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
    let Expression::CallExpression(call) = expression.without_parentheses() else { return None };
    call.arguments.get(1)?.as_expression()
}

pub fn schema_shape(shapes: &Shapes, schema: &Expression) -> Option<Shape> {
    match schema.without_parentheses() {
        Expression::Identifier(name) => shapes.named.get(name.name.as_str()).cloned(),
        other => object_of(other).map(schema_fields),
    }
}

pub fn model_shape(shapes: &Shapes, expression: &Expression) -> Option<Shape> {
    schema_shape(shapes, exported_model(expression)?)
}

fn schema_fields(object: &ObjectExpression) -> Shape {
    let found = object.properties.iter().filter_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => {
            Some((key_name(&property.key)?, schema_field(&property.value)))
        }
        ObjectPropertyKind::SpreadProperty(_) => None,
    });
    found.collect()
}

fn mongoose_type(name: &str) -> Type {
    match name {
        "Boolean" => Type::Flag,
        "Number" => Type::Number,
        "String" => Type::Text,
        _ => Type::Other,
    }
}

fn schema_field(value: &Expression) -> Decl {
    let mut decl = Decl::default();
    match value.without_parentheses() {
        Expression::Identifier(name) => decl.kind = Some(mongoose_type(&name.name)),
        Expression::ObjectExpression(object) => mongoose_field(&mut decl, object),
        other => zod_field(&mut decl, other),
    }
    decl
}

fn mongoose_field(decl: &mut Decl, object: &ObjectExpression) {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else { continue };
        let value = property.value.without_parentheses();
        match key_name(&property.key).as_deref() {
            Some("type") => {
                if let Expression::Identifier(name) = value {
                    decl.kind = Some(mongoose_type(&name.name));
                }
            }
            Some("min") => limit(decl, "min", number(Some(value))),
            Some("required") if matches!(value, Expression::BooleanLiteral(found) if found.value) => {
                decl.refuses_empty = true;
            }
            Some("default") => {
                decl.default = match value {
                    Expression::BooleanLiteral(found) => Some(found.value.to_string()),
                    Expression::NumericLiteral(found) => Some(found.value.to_string()),
                    Expression::StringLiteral(found) => found.value.as_str().map(String::from),
                    _ => None,
                }
            }
            _ => {}
        }
    }
}

fn zod_field(decl: &mut Decl, expression: &Expression) {
    let Expression::CallExpression(call) = expression.without_parentheses() else { return };
    let Expression::StaticMemberExpression(member) = call.callee.without_parentheses() else { return };
    let name = member.property.name.as_str();
    match name {
        "boolean" => decl.kind = Some(Type::Flag),
        "number" | "int" => decl.kind = decl.kind.or(Some(Type::Number)),
        "string" => decl.kind = Some(Type::Text),
        "array" | "object" | "date" | "enum" | "union" | "record" => decl.kind = Some(Type::Other),
        _ => limit(decl, name, number(call.arguments.first().and_then(Argument::as_expression))),
    }
    zod_field(decl, &member.object);
}

fn decorated(decl: &mut Decl, decorators: &[Decorator]) {
    for decorator in decorators {
        let Expression::CallExpression(call) = &decorator.expression else { continue };
        let Expression::Identifier(name) = &call.callee else { continue };
        limit(decl, &name.name, number(call.arguments.first().and_then(Argument::as_expression)));
    }
}
