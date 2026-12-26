//! Whether a variable is final or effectively final, and the renaming fixes of a local variable.
use super::Context;
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::Binding;
use tree_sitter::Node;

/// The declaration of a local variable or parameter named `name` seen from `usage`: its name node, the node that
/// declares it, whether it starts with a value, and the node whose subtree is its scope.
pub struct Local<'t> {
    pub name: Node<'t>,
    pub declaration: Node<'t>,
    pub initialized: bool,
    pub scope: Node<'t>,
}

fn parameter_names(list: Option<Node<'_>>) -> Vec<Node<'_>> {
    let parts = list.map_or_default(named_children);
    parts
        .into_iter()
        .filter(|part| {
            matches!(
                part.kind(),
                "formal_parameter" | "spread_parameter" | "catch_formal_parameter"
            )
        })
        .filter_map(|part| {
            part.child_by_field_name("name").or_else(|| {
                children(part)
                    .into_iter()
                    .find(|inner| inner.kind() == "variable_declarator")
                    .and_then(|d| d.child_by_field_name("name"))
            })
        })
        .collect()
}

pub fn local_of<'t>(context: &Context, usage: Node<'t>, name: &str) -> Option<Local<'t>> {
    let mut child = usage;
    while let Some(above) = parent(child) {
        let locals = locals_of(above, usage.start_byte());
        if let Some(local) = locals.into_iter().find(|local| context.text(local.name) == name) {
            return Some(local);
        }
        if matches!(
            above.kind(),
            "method_declaration" | "constructor_declaration" | "class_body"
        ) {
            return None;
        }
        child = above;
    }
    None
}

/// The variables `scope` itself declares that a place at `before` can see.
fn locals_of(scope: Node<'_>, before: usize) -> Vec<Local<'_>> {
    let found: Vec<(Node, Node)> = match scope.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" | "for_statement" => {
            let is_seen = |part: &Node| {
                part.kind() == "local_variable_declaration"
                    && (scope.kind() == "for_statement" || part.end_byte() <= before)
            };
            let statements = children(scope).into_iter().filter(is_seen);
            return statements.flat_map(|statement| declared(scope, statement)).collect();
        }
        "method_declaration" | "constructor_declaration" => {
            let names = parameter_names(scope.child_by_field_name("parameters"));
            names.into_iter().map(|name| (name, name)).collect()
        }
        "lambda_expression" => {
            let list = scope.child_by_field_name("parameters");
            let names = match list.map(|list| (list, list.kind())) {
                Some((single, "identifier")) => vec![single],
                Some((inferred, "inferred_parameters")) => {
                    let parts = named_children(inferred).into_iter();
                    parts.filter(|part| part.kind() == "identifier").collect()
                }
                _ => parameter_names(list),
            };
            names.into_iter().map(|name| (name, name)).collect()
        }
        "catch_clause" => {
            let mut parts = children(scope).into_iter();
            let parameter = parts.find(|part| part.kind() == "catch_formal_parameter");
            let name = parameter.and_then(|parameter| parameter.child_by_field_name("name"));
            name.map(|name| (name, name)).into_iter().collect()
        }
        "enhanced_for_statement" => {
            let name = scope.child_by_field_name("name");
            name.map(|name| (scope, name)).into_iter().collect()
        }
        "try_with_resources_statement" => {
            let resources = scope.child_by_field_name("resources").map_or_default(named_children);
            let seen = resources.into_iter().filter(|resource| resource.end_byte() <= before);
            seen.filter_map(|resource| Some((resource, resource.child_by_field_name("name")?)))
                .collect()
        }
        _ => Vec::new(),
    };
    let locals = found.into_iter().map(|(declaration, name)| Local {
        name,
        declaration,
        initialized: true,
        scope,
    });
    locals.collect()
}

fn declared<'t>(scope: Node<'t>, statement: Node<'t>) -> impl Iterator<Item = Local<'t>> {
    declarators(statement).into_iter().filter_map(move |declarator| {
        Some(Local {
            name: declarator.child_by_field_name("name")?,
            declaration: statement,
            initialized: declarator.child_by_field_name("value").is_some(),
            scope,
        })
    })
}

pub fn assignments(context: &Context, scope: Node, name: &str, after: usize) -> (usize, bool) {
    let (mut count, mut compound) = (0, false);
    walk(scope, |node| {
        if node.start_byte() < after {
            return;
        }
        let target = match node.tag() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => node.named_child(0),
            _ => None,
        };
        if target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name)
            && !in_unreached_update(node)
        {
            count += 1;
            compound |= node.kind() == "update_expression"
                || node
                    .child_by_field_name("operator")
                    .is_some_and(|op| context.text(op) != "=");
        }
    });
    (count, compound)
}

/// Whether a node is in the update of a `for` whose body always leaves it by `break`, `return` or `throw` and has no
/// `continue`: javac's flow analysis takes that code as unreachable, where an assignment does not make a variable
/// that is already set stop being effectively final.
fn in_unreached_update(node: Node) -> bool {
    let mut at = parent(node);
    while let Some(above) = at {
        if above.kind() == "for_statement" {
            let in_update = above
                .child_by_field_name("update")
                .is_some_and(|update| update.start_byte() <= node.start_byte() && node.end_byte() <= update.end_byte());
            return in_update && above.child_by_field_name("body").is_some_and(never_completes);
        }
        at = parent(above);
    }
    false
}

fn never_completes(body: Node) -> bool {
    let last = if body.kind() == "block" {
        named_children(body)
            .into_iter()
            .rfind(|part| !part.kind().ends_with("comment"))
    } else {
        Some(body)
    };
    let mut continues = false;
    walk(body, |inner| continues |= inner.kind() == "continue_statement");
    !continues
        && last.is_some_and(|last| matches!(last.kind(), "break_statement" | "return_statement" | "throw_statement"))
}

/// Whether an assignment to the variable sits in a loop that is inside the variable's scope: it can run again.
fn assigned_in_loop(context: &Context, scope: Node, name: &str, after: usize) -> bool {
    let mut found = false;
    walk(scope, |node| {
        let target = (node.kind() == "assignment_expression" && node.start_byte() >= after)
            .then(|| node.child_by_field_name("left"))
            .flatten();
        if !target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name) {
            return;
        }
        let mut up = parent(node);
        while let Some(above) = up.filter(|above| above.id() != scope.id()) {
            if matches!(
                above.kind(),
                "while_statement" | "do_statement" | "for_statement" | "enhanced_for_statement"
            ) {
                found = true;
            }
            up = parent(above);
        }
    });
    found
}

/// `Symbol` flags FINAL or EFFECTIVELY_FINAL: a final variable, or a local or parameter that is not assigned again.
pub fn considered_final(context: &Context, usage: Node) -> bool {
    let name = context.text(usage);
    match context.resolver.binding(usage, name) {
        Some(Binding::Field(_, _, field)) => field.flags & crate::java::types::model::flag::FINAL != 0,
        Some(Binding::Local(_)) => {
            let Some(local) = local_of(context, usage, name) else {
                return false;
            };
            if has_modifier(local.declaration, "final") {
                return true;
            }
            let (count, compound) = assignments(context, local.scope, name, local.name.end_byte());
            if local.initialized {
                count == 0
            } else {
                !compound && count <= 2 && !assigned_in_loop(context, local.scope, name, local.name.end_byte())
            }
        }
        None => false,
    }
}

/// Renames a variable at its declaration and at each use in its scope.
pub fn rename_variable(context: &Context, local: &Local, old: &str, new: &str, declaration: bool) -> Fix {
    let mut fix = if declaration {
        Fix::replace(local.name.start_byte(), local.name.end_byte(), new)
    } else {
        Fix::new()
    };
    walk(local.scope, |node| {
        if node.kind() != "identifier" || node.start_byte() <= local.name.start_byte() || context.text(node) != old {
            return;
        }
        let Some(above) = parent(node) else { return };
        let reference = match above.kind() {
            "method_invocation" => above
                .child_by_field_name("name")
                .is_none_or(|written| written.id() != node.id()),
            "field_access" => above
                .child_by_field_name("field")
                .is_none_or(|written| written.id() != node.id()),
            "variable_declarator" => above
                .child_by_field_name("value")
                .is_some_and(|written| written.id() == node.id()),
            "formal_parameter" | "method_declaration" | "scoped_identifier" | "labeled_statement"
            | "break_statement" | "continue_statement" | "annotation" | "marker_annotation" => false,
            _ => true,
        };
        if reference && local_of(context, node, old).is_some_and(|found| found.name.id() == local.name.id()) {
            fix = std::mem::take(&mut fix).and(node.start_byte(), node.end_byte(), new);
        }
    });
    fix
}
