//! The variables `StatementSwitchToExpressionSwitch` hoists above the arrow switch: those a colon case declares and a
//! later case uses. The direct conversion prints their declarations first.
use super::switch_cases::statements_of;
use super::switch_fixes::{is_variable_use, rendered_declaration, written_type};
use super::Context;
use super::deep::builder::{local_classes, pretty, printable};
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// A variable a case declares: its declaration statement and its declarator.
#[derive(Clone, Copy)]
pub(super) struct Declared<'t> {
    statement: Node<'t>,
    declarator: Node<'t>,
    /// Declared in a block that is the case's only statement: nothing after the block can use it.
    scoped: bool,
}

pub(super) enum Hoisting<'t> {
    /// The variables to hoist, in the order Error Prone prints them.
    Hoist(Vec<Declared<'t>>),
    /// Error Prone gives no fix at all: a hoisted variable's name is declared again in the switch.
    Conflict,
    /// A pattern binds the name, whose scope the engine does not follow.
    Unsure,
}

fn name<'t>(context: &'t Context, declared: &Declared) -> &'t str {
    declared.declarator.child_by_field_name("name").map_or("", |name| context.text(name))
}

/// The variables a case declares among its top-level statements, as `extractSymbolsDefinedInStatementBlock` lists them.
pub(super) fn declared_in<'t>(case: Node<'t>) -> Vec<Declared<'t>> {
    let statements = statements_of(case);
    let scoped = statements.first().and_then(|first| parent(*first)).is_some_and(|holder| holder.kind() == "block");
    statements
        .into_iter()
        .filter(|statement| statement.kind() == "local_variable_declaration")
        .flat_map(|statement| {
            children(statement).into_iter().filter(|part| part.kind() == "variable_declarator").map(move |declarator| Declared { statement, declarator, scoped })
        })
        .collect()
}

/// Whether a node declares the name for what follows it in `holder`, or for all of `holder`.
fn declares_in(context: &Context, holder: Node, before: usize, wanted: &str) -> bool {
    let named = |node: Node| node.child_by_field_name("name").is_some_and(|name| context.text(name) == wanted);
    let declarators = |node: Node| children(node).into_iter().any(|part| part.kind() == "variable_declarator" && named(part));
    match holder.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" => {
            children(holder).into_iter().any(|part| part.kind() == "local_variable_declaration" && part.start_byte() < before && declarators(part))
        }
        "class_body" => children(holder).into_iter().any(|part| part.kind() == "field_declaration" && declarators(part)),
        "for_statement" => holder.child_by_field_name("init").is_some_and(|init| init.kind() == "local_variable_declaration" && declarators(init)),
        "enhanced_for_statement" | "catch_clause" | "try_with_resources_statement" | "lambda_expression" | "method_declaration" | "constructor_declaration" => {
            let mut found = false;
            walk(holder, |node| found |= node.kind() == "identifier" && context.text(node) == wanted && declares(node) && owner(node).is_some_and(|at| at.id() == holder.id()));
            found
        }
        _ => false,
    }
}

/// The node whose scope a declared parameter, resource or loop variable belongs to.
fn owner(identifier: Node) -> Option<Node> {
    let mut above = parent(identifier);
    while let Some(at) = above {
        if matches!(at.kind(), "enhanced_for_statement" | "catch_clause" | "try_with_resources_statement" | "lambda_expression" | "method_declaration" | "constructor_declaration") {
            return Some(at);
        }
        if matches!(at.kind(), "block" | "class_body") {
            return None;
        }
        above = parent(at);
    }
    None
}

/// Whether a use of the name inside the case stands for the variable an earlier case declared: no declaration of the
/// same name between it and the switch covers it.
fn uses_original(context: &Context, use_site: Node, switch: Node, wanted: &str) -> bool {
    let mut inner = use_site;
    let mut above = parent(use_site);
    while let Some(at) = above {
        if at.id() == switch.id() {
            return true;
        }
        if declares_in(context, at, inner.start_byte(), wanted) {
            return false;
        }
        inner = at;
        above = parent(at);
    }
    true
}

fn uses(context: &Context, switch: Node, case: Node, wanted: &str) -> bool {
    let mut found = false;
    walk(case, |node| found |= node.kind() == "identifier" && context.text(node) == wanted && is_variable_use(node) && uses_original(context, node, switch, wanted));
    found
}

fn bound_by_pattern(context: &Context, switch: Node, wanted: &str) -> bool {
    let mut found = false;
    walk(switch, |node| {
        found |= node.kind() == "identifier" && context.text(node) == wanted && parent(node).is_some_and(|holder| matches!(holder.kind(), "type_pattern" | "record_pattern_component"))
    });
    found
}

/// Whether an identifier names a variable where it is declared.
fn declares(identifier: Node) -> bool {
    parent(identifier).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "variable_declarator" | "formal_parameter" | "catch_formal_parameter" | "resource" | "enhanced_for_statement" | "lambda_expression" | "inferred_parameters" | "type_pattern"
                | "record_pattern_component"
        ) && !is_variable_use(identifier)
    })
}

fn declared_again(context: &Context, switch: Node, declared: &Declared) -> bool {
    let original = declared.declarator.child_by_field_name("name").map(|name| name.id());
    let wanted = name(context, declared);
    let mut found = false;
    walk(switch, |node| found |= node.kind() == "identifier" && Some(node.id()) != original && context.text(node) == wanted && declares(node));
    found
}

/// Follows the loop of `analyzeSwitchTree` over the cases: what each case uses of the variables earlier cases declared.
pub(super) fn hoisting<'t>(context: &Context, switch: Node<'t>, cases: &[Node<'t>]) -> Hoisting<'t> {
    let mut earlier: Vec<Declared> = Vec::new();
    let mut hoisted: Vec<Declared> = Vec::new();
    for case in cases {
        for declared in &earlier {
            let wanted = name(context, declared);
            if declared.scoped || !uses(context, switch, *case, wanted) {
                continue;
            }
            if bound_by_pattern(context, switch, wanted) {
                return Hoisting::Unsure;
            }
            if declared_again(context, switch, declared) {
                return Hoisting::Conflict;
            }
            if !hoisted.iter().any(|known| known.declarator.id() == declared.declarator.id()) {
                hoisted.push(*declared);
            }
        }
        earlier.extend(declared_in(*case));
    }
    Hoisting::Hoist(hoisted)
}
/// Whether the direct conversion stays off: a hoisted variable is an array (or its type is not known).
pub(super) fn blocks_direct(context: &Context, hoisted: &[Declared]) -> Option<bool> {
    for declared in hoisted {
        if declared.declarator.child_by_field_name("dimensions").is_some() {
            return Some(true);
        }
        match variable_type(context, declared)? {
            Printed::Array => return Some(true),
            Printed::Text(_) => {}
        }
    }
    Some(false)
}

enum Printed {
    Array,
    Text(String),
}

fn variable_type(context: &Context, declared: &Declared) -> Option<Printed> {
    let written = written_type(context, declared.statement)?;
    if written != "var" {
        return Some(if written.trim_end().ends_with(']') { Printed::Array } else { Printed::Text(written.to_string()) });
    }
    let value = declared.declarator.child_by_field_name("value")?;
    let kind = context.resolver.type_of(value)?;
    if matches!(kind, Type::Array(_)) {
        return Some(Printed::Array);
    }
    let generic = matches!(&kind, Type::Class(_, arguments) if !arguments.is_empty());
    let diamond = value.kind() != "object_creation_expression" || context.text(value).split('(').next().unwrap_or_default().replace(char::is_whitespace, "").ends_with("<>");
    if !printable(&kind, value) || (generic && diamond) || local_classes(context) {
        return None;
    }
    Some(Printed::Text(pretty(context, &kind)))
}

/// The hoisted declarations as `renderHoistedVariables` prints them, `None` when the engine cannot print them.
pub(super) fn rendered(context: &Context, switch: Node, hoisted: &[Declared]) -> Option<String> {
    let mut text = String::new();
    if !hoisted.is_empty() && parent(switch).is_some_and(|holder| holder.kind() == "labeled_statement") {
        text.push_str("{\n");
    }
    for declared in hoisted {
        let Printed::Text(kind) = variable_type(context, declared)? else { return None };
        text.push_str(&rendered_declaration(context, declared.statement, declared.declarator, &kind));
        text.push_str(&format!(" {};\n", name(context, declared)));
    }
    Some(text)
}
