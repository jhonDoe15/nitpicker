//! Checks about fields: constants that are better inlined, and static fields that hold a `Throwable`.
use super::Context;
use super::fixes::Fix;
use super::lookup::field_of;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const EMPTY_NAMES: &[&str] = &["EMPTY", "EMPTY_STR", "EMPTY_STRING"];

fn empty_string_literal(context: &Context, value: Node) -> bool {
    value.kind() == "string_literal"
        && crate::java::types::expr::literal_text(context.file, value).is_some_and(|text| text.is_empty())
}

pub fn inline_trivial_constant(context: &Context, root: Node) {
    if !EMPTY_NAMES.iter().any(|name| context.file.text.contains(name)) {
        return;
    }
    let mut constants: Vec<Constant> = Vec::new();
    walk(root, |node| {
        let modifiers = ["private", "static", "final"];
        if node.kind() == "field_declaration" && modifiers.iter().all(|word| has_modifier(node, word)) {
            let found = declarators(node).into_iter();
            constants.extend(found.filter_map(|declarator| Constant::of(context, node, declarator)));
        }
    });
    if constants.is_empty() {
        return;
    }
    walk(root, |node| {
        let name = match node.kind() {
            "identifier" => Some(node),
            "field_access" => node.child_by_field_name("field"),
            _ => return,
        };
        let is_named = name.is_some_and(|name| EMPTY_NAMES.contains(&context.text(name)));
        if !is_named || !super::values::value_name(node) {
            return;
        }
        let Some((declaring, field)) = field_of(context, node) else {
            return;
        };
        for constant in &mut constants {
            if constant.owner == declaring.name && context.text(constant.name) == field.name {
                constant.uses.push(node);
            }
        }
    });
    for Constant {
        declaration,
        name,
        uses,
        ..
    } in constants
    {
        let removed = Fix::replace(declaration.start_byte(), declaration.end_byte(), "");
        let fix = uses
            .iter()
            .fold(removed, |fix, used| fix.and(used.start_byte(), used.end_byte(), "\"\""));
        let message = "Consider inlining this constant";
        context.report_fixed("InlineTrivialConstant", declaration, name.start_byte(), message, &[fix]);
    }
}

/// A private constant that holds the empty string, with the places that read it.
struct Constant<'t> {
    declaration: Node<'t>,
    name: Node<'t>,
    owner: String,
    uses: Vec<Node<'t>>,
}

impl<'t> Constant<'t> {
    fn of(context: &Context, declaration: Node<'t>, declarator: Node<'t>) -> Option<Self> {
        let name = declarator.child_by_field_name("name")?;
        if !EMPTY_NAMES.contains(&context.text(name))
            || !empty_string_literal(context, declarator.child_by_field_name("value")?)
        {
            return None;
        }
        let is_string = matches!(
            context.resolver.declared_type(declaration, Some(declarator)),
            Some(Type::Class(kind, _)) if kind == "java.lang.String"
        );
        if !is_string || context.suppressed("InlineTrivialConstant", declaration) {
            return None;
        }
        Some(Self {
            declaration,
            name,
            owner: crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, declaration)?,
            uses: Vec::new(),
        })
    }
}

const THROWABLE: &str = "Saving instances of Throwable in static fields is discouraged, prefer to create them on-demand when an exception is thrown";

fn throwable(context: &Context, kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if context.resolver.index.is_subtype(name, "java.lang.Throwable"))
}

pub fn static_assignment_of_throwable(context: &Context, node: Node) {
    match node.tag() {
        "field_declaration" if has_modifier(node, "static") => {
            for declarator in declarators(node) {
                let Some(name) = declarator.child_by_field_name("name") else {
                    continue;
                };
                if declarator.child_by_field_name("value").is_none() {
                    continue;
                }
                let kind = context.resolver.declared_type(node, Some(declarator));
                if kind.is_some_and(|kind| throwable(context, &kind)) {
                    context.report_fixed("StaticAssignmentOfThrowable", node, name.start_byte(), THROWABLE, &[]);
                }
            }
        }
        "method_declaration" => {
            let Some(body) = node.child_by_field_name("body") else {
                return;
            };
            scan_assignments(context, body, node);
        }
        _ => {}
    }
}

fn scan_assignments(context: &Context, node: Node, method: Node) {
    for part in children(node) {
        if matches!(
            part.tag(),
            "class_declaration" | "class_body" | "interface_declaration" | "enum_declaration" | "record_declaration"
        ) {
            continue;
        }
        if part.tag() == "assignment_expression" {
            check_assignment(context, part, method);
        }
        scan_assignments(context, part, method);
    }
}

fn check_assignment(context: &Context, assignment: Node, method: Node) {
    let (Some(left), Some(operator)) = (
        assignment.child_by_field_name("left"),
        assignment.child_by_field_name("operator"),
    ) else {
        return;
    };
    if context.text(operator) != "=" {
        return;
    }
    let Some((_, field)) = field_of(context, left) else {
        return;
    };
    if field.flags & flag::STATIC != 0 && throwable(context, &field.kind) {
        context.report_fixed(
            "StaticAssignmentOfThrowable",
            method,
            operator.start_byte(),
            THROWABLE,
            &[],
        );
    }
}
