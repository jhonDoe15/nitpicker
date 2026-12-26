use super::shapes::{Scope, statements_in};
use super::units::member_visibility;
use crate::context::{Member, MemberKind, Shape, Visibility};
use crate::engine::source::{SourceFile, named_children};
use crate::java::helpers::{annotation_names, declarators, has_modifier, simple_name};
use std::collections::HashSet;
use tree_sitter::Node;

const ENTRY_ANNOTATIONS: &[&str] = &[
    "Scheduled",
    "EventListener",
    "KafkaListener",
    "RabbitListener",
    "JmsListener",
    "SqsListener",
    "MessageMapping",
    "QueryMapping",
    "MutationMapping",
    "SchemaMapping",
    "ExceptionHandler",
    "Bean",
    "Path",
    "GET",
    "POST",
    "PUT",
    "DELETE",
    "PATCH",
];

pub struct Owner<'o> {
    pub visibility: Visibility,
    pub in_interface: bool,
    pub fields: &'o HashSet<String>,
    pub components: usize,
}

pub fn field_names(file: &SourceFile, items: &[Node]) -> HashSet<String> {
    items
        .iter()
        .filter(|item| matches!(item.kind(), "field_declaration" | "constant_declaration"))
        .flat_map(|item| declarators(*item))
        .filter_map(|declarator| declarator.child_by_field_name("name"))
        .map(|name| file.text_of(name).to_string())
        .collect()
}

fn annotated(file: &SourceFile, declaration: Node, wanted: impl Fn(&str) -> bool) -> bool {
    annotation_names(file, declaration)
        .iter()
        .any(|name| wanted(simple_name(name)))
}

fn entry(file: &SourceFile, declaration: Node) -> bool {
    annotated(file, declaration, |name| {
        (name.ends_with("Mapping") && name != "Mapping") || ENTRY_ANNOTATIONS.contains(&name)
    })
}

pub fn parameter_names<'f>(file: &'f SourceFile, declaration: Node) -> Vec<&'f str> {
    let Some(parameters) = declaration.child_by_field_name("parameters") else {
        return Vec::new();
    };
    named_children(parameters)
        .into_iter()
        .filter(|parameter| matches!(parameter.kind(), "formal_parameter" | "spread_parameter"))
        .map(|parameter| {
            let name = parameter.child_by_field_name("name").or_else(|| {
                named_children(parameter)
                    .into_iter()
                    .rev()
                    .find(|part| part.kind() == "variable_declarator")
            });
            name.map_or("", |name| {
                file.text_of(name.child_by_field_name("name").unwrap_or(name))
            })
        })
        .collect()
}

struct Measured {
    name: String,
    kind: MemberKind,
    parameters: usize,
    statements: u32,
    is_abstract: bool,
    shape: Shape,
}

fn callable(file: &SourceFile, item: Node, owner: &Owner) -> Measured {
    let parameters = parameter_names(file, item);
    let body = item.child_by_field_name("body");
    let scope = Scope {
        file,
        parameters: &parameters,
        fields: owner.fields,
    };
    let name = item
        .child_by_field_name("name")
        .map_or_else(String::new, |name| file.text_of(name).to_string());
    let statements = body.map_or(0, statements_in);
    if item.kind() == "method_declaration" || item.kind() == "annotation_type_element_declaration" {
        let shape = body.map_or(Shape::Body, |body| scope.method_shape(body));
        let is_abstract = body.is_none();
        let kind = MemberKind::Method;
        return Measured {
            name,
            kind,
            parameters: parameters.len(),
            statements,
            is_abstract,
            shape,
        };
    }
    let compact = item.kind() == "compact_constructor_declaration";
    let count = if compact { owner.components } else { parameters.len() };
    let shape = body.map_or(Shape::Accessor, |body| {
        if compact {
            Shape::Body
        } else {
            scope.constructor_shape(body)
        }
    });
    let shape = if compact && statements == 0 {
        Shape::Accessor
    } else {
        shape
    };
    Measured {
        name,
        kind: MemberKind::Constructor,
        parameters: count,
        statements,
        is_abstract: false,
        shape,
    }
}

fn fields(file: &SourceFile, item: Node, owner: &Owner) -> Vec<Measured> {
    let constant = owner.in_interface
        || item.kind() == "constant_declaration"
        || (has_modifier(item, "static") && has_modifier(item, "final"));
    let shape = if constant { Shape::Constant } else { Shape::Body };
    declarators(item)
        .into_iter()
        .map(|declarator| {
            let name = declarator
                .child_by_field_name("name")
                .map_or("", |name| file.text_of(name))
                .to_string();
            let statements = declarator
                .child_by_field_name("value")
                .map_or(0, |value| 1 + statements_in(value));
            Measured {
                name,
                kind: MemberKind::Field,
                parameters: 0,
                statements,
                is_abstract: false,
                shape,
            }
        })
        .collect()
}

pub fn member(file: &SourceFile, item: Node, owner: &Owner) -> Vec<Member> {
    let measured = match item.kind() {
        "method_declaration"
        | "annotation_type_element_declaration"
        | "constructor_declaration"
        | "compact_constructor_declaration" => vec![callable(file, item, owner)],
        "field_declaration" | "constant_declaration" => fields(file, item, owner),
        "static_initializer" | "block" => {
            let statements = statements_in(item);
            let kind = MemberKind::Initializer;
            let name = String::new();
            vec![Measured {
                name,
                kind,
                parameters: 0,
                statements,
                is_abstract: false,
                shape: Shape::Body,
            }]
        }
        _ => Vec::new(),
    };
    let visibility = member_visibility(owner.visibility, owner.in_interface, item);
    let overrides = annotated(file, item, |name| name == "Override");
    let entry = entry(file, item);
    measured
        .into_iter()
        .map(|measured| Member {
            name: measured.name,
            kind: measured.kind,
            line: file.line(item),
            visibility,
            parameters: measured.parameters as u32,
            statements: measured.statements,
            is_abstract: measured.is_abstract,
            overrides,
            entry,
            shape: measured.shape,
        })
        .collect()
}
