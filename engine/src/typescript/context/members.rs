use super::shapes::{self, Callable};
use crate::context::{Member, MemberKind, Shape, Type, TypeKind, Visibility};
use crate::typescript::ParsedFile;
use oxc_ast::ast::PropertyDefinitionType;
use oxc_ast::ast::{Class, ClassElement, Expression, Function, MethodDefinition, MethodDefinitionKind};
use oxc_ast::ast::{MethodDefinitionType, ObjectExpression, ObjectPropertyKind, PropertyDefinition, PropertyKey};
use oxc_ast::ast::{PropertyKind, Statement, TSAccessibility, TSTypeName};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use std::collections::HashSet;

pub struct Reader<'r, 'a> {
    pub file: &'r ParsedFile<'a>,
    pub bound: &'r HashSet<String>,
}

const THROWABLES: &[&str] = &["Error", "Exception"];

struct Count(u32);

impl<'a> Visit<'a> for Count {
    fn visit_statement(&mut self, it: &Statement<'a>) {
        let silent = matches!(
            it,
            Statement::BlockStatement(_)
                | Statement::EmptyStatement(_)
                | Statement::LabeledStatement(_)
                | Statement::TSTypeAliasDeclaration(_)
                | Statement::TSInterfaceDeclaration(_)
        );
        self.0 += u32::from(!silent);
        walk::walk_statement(self, it);
    }
}

pub fn statements_within(value: &Expression) -> u32 {
    let mut count = Count(0);
    count.visit_expression(value);
    count.0
}

pub fn statements_in(statement: &Statement) -> u32 {
    let mut count = Count(0);
    walk::walk_statement(&mut count, statement);
    count.0
}

fn key_name(key: &PropertyKey) -> String {
    match key {
        PropertyKey::PrivateIdentifier(name) => format!("#{}", name.name),
        _ => key
            .static_name()
            .and_then(|name| name.as_str().map(String::from))
            .unwrap_or_default(),
    }
}

fn unit(name: &str, kind: MemberKind, line: usize) -> Member {
    Member {
        name: name.to_string(),
        kind,
        line,
        visibility: Visibility::Hidden,
        parameters: 0,
        statements: 0,
        is_abstract: false,
        overrides: false,
        entry: false,
        shape: Shape::Body,
    }
}

impl Reader<'_, '_> {
    fn line(&self, offset: u32) -> usize {
        self.file.lines.line(offset) as usize
    }

    fn measured(&self, name: &str, kind: MemberKind, start: u32, callable: &Callable) -> Member {
        let mut member = unit(name, kind, self.line(start));
        member.parameters = callable.parameters();
        member.statements = callable.statements();
        member.shape = shapes::method(self, callable);
        member
    }
}

pub fn function(reader: &Reader, name: &str, function: &Function) -> Member {
    let callable = Callable::function(function);
    reader.measured(name, MemberKind::Method, function.span.start, &callable)
}

pub fn variable(reader: &Reader, name: &str, value: Option<&Expression>, constant: bool, start: u32) -> Member {
    if let Some(callable) = value.and_then(Callable::expression) {
        return reader.measured(name, MemberKind::Method, start, &callable);
    }
    let mut member = unit(name, MemberKind::Field, reader.line(start));
    if let Some(value) = value {
        member.statements = 1 + statements_within(value);
    }
    member.shape = if constant { Shape::Constant } else { Shape::Body };
    member
}

pub fn behaves(object: &ObjectExpression) -> bool {
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => Callable::expression(&property.value).is_some(),
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

fn holder(name: &str, line: usize, data: bool, supertypes: Vec<String>, members: Vec<Member>) -> Type {
    let name = name.to_string();
    Type {
        name,
        kind: TypeKind::Class,
        line,
        visibility: Visibility::Hidden,
        data,
        supertypes,
        members,
    }
}

pub fn object(reader: &Reader, name: &str, object: &ObjectExpression) -> Type {
    let members = object
        .properties
        .iter()
        .filter_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let name = key_name(&property.key);
            let start = property.span.start;
            let mut member = variable(reader, &name, Some(&property.value), false, start);
            if matches!(property.kind, PropertyKind::Get | PropertyKind::Set) && member.shape == Shape::PassThrough {
                member.shape = Shape::Body;
            }
            member.visibility = Visibility::Module;
            Some(member)
        })
        .collect();
    holder(name, reader.line(object.span.start), false, Vec::new(), members)
}

fn supertypes(class: &Class) -> Vec<String> {
    let extended = class.heritage.iter().filter_map(|heritage| match &heritage.expression {
        Expression::Identifier(name) => Some(name.name.to_string()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    });
    let implemented = class.implements.iter().filter_map(|clause| match &clause.expression {
        TSTypeName::IdentifierReference(name) => Some(name.name.to_string()),
        TSTypeName::QualifiedName(name) => Some(name.right.name.to_string()),
        TSTypeName::ThisExpression(_) => None,
    });
    extended.chain(implemented).collect()
}

fn open(accessibility: Option<TSAccessibility>, name: &str) -> Visibility {
    if accessibility == Some(TSAccessibility::Private) || name.starts_with('#') {
        Visibility::Hidden
    } else {
        Visibility::Module
    }
}

fn method(reader: &Reader, method: &MethodDefinition) -> Option<Member> {
    let name = key_name(&method.key);
    let is_abstract = method.r#type == MethodDefinitionType::TSAbstractMethodDefinition;
    if method.value.body.is_none() && !is_abstract {
        return None;
    }
    let callable = Callable::function(&method.value);
    let constructor = method.kind == MethodDefinitionKind::Constructor;
    let kind = if constructor {
        MemberKind::Constructor
    } else {
        MemberKind::Method
    };
    let mut member = reader.measured(&name, kind, method.span.start, &callable);
    if constructor {
        member.shape = shapes::constructor(reader, &callable);
    }
    member.visibility = open(method.accessibility, &name);
    member.is_abstract = is_abstract;
    member.overrides = method.r#override;
    member.entry = !method.decorators.is_empty();
    Some(member)
}

fn property(reader: &Reader, property: &PropertyDefinition) -> Member {
    let name = key_name(&property.key);
    let constant = property.readonly;
    let mut member = variable(reader, &name, property.value.as_ref(), constant, property.span.start);
    member.is_abstract = property.r#type == PropertyDefinitionType::TSAbstractPropertyDefinition;
    if property.value.is_none() && constant {
        member.shape = Shape::Constant;
    }
    member.visibility = open(property.accessibility, &name);
    member.entry = !property.decorators.is_empty();
    member
}

pub fn class(reader: &Reader, name: &str, class: &Class) -> Type {
    let members = class
        .body
        .body
        .iter()
        .filter_map(|element| match element {
            ClassElement::MethodDefinition(definition) => method(reader, definition),
            ClassElement::PropertyDefinition(definition) => Some(property(reader, definition)),
            ClassElement::StaticBlock(block) => {
                let mut count = Count(0);
                block.body.iter().for_each(|statement| count.visit_statement(statement));
                let mut member = unit("", MemberKind::Initializer, reader.line(block.span().start));
                member.statements = count.0;
                Some(member)
            }
            _ => None,
        })
        .collect();
    let supertypes = supertypes(class);
    let data = class.heritage.is_some()
        && supertypes
            .first()
            .is_some_and(|base| THROWABLES.iter().any(|suffix| base.ends_with(suffix)));
    holder(name, reader.line(class.span.start), data, supertypes, members)
}
