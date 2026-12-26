//! Error Prone's `AssertThrowsUtils.tryFailToAssertThrows`, the fix MissingFail and TryFailRefactoring offer, with
//! `VariableNamer`, and TryFailRefactoring itself.
use super::Context;
use super::assert_throws::{Statement, javac_statements};
use super::fixes::Fix;
use super::junit_tests::is_test_case;
use crate::engine::source::{named_children, walk};
use std::collections::HashSet;
use std::fmt::Write as _;
use tree_sitter::Node;

/// `SuggestedFixes.VariableNamer`: the names seen from the method, and each name it hands out.
pub struct Namer(HashSet<String>);

impl Namer {
    pub fn at(context: &Context, method: Node) -> Namer {
        Namer(super::idents::all_idents(context, method))
    }
    pub fn from(names: HashSet<String>) -> Namer {
        Namer(names)
    }
    pub fn avoid_shadowing(&mut self, name: &str) -> String {
        let mut index = 1;
        loop {
            let candidate = if index == 1 {
                name.to_string()
            } else {
                format!("{name}{index}")
            };
            if self.0.insert(candidate.clone()) {
                return candidate;
            }
            index += 1;
        }
    }
}

pub fn catches(tree: Node) -> Vec<Node> {
    named_children(tree)
        .into_iter()
        .filter(|part| part.kind() == "catch_clause")
        .collect()
}

pub fn catch_parameter(clause: Node) -> Option<Node> {
    named_children(clause)
        .into_iter()
        .find(|part| part.kind() == "catch_formal_parameter")
}

pub fn catch_type(parameter: Node) -> Option<Node> {
    named_children(parameter)
        .into_iter()
        .find(|part| part.kind() == "catch_type")
}

fn parameter_comment(text: &str) -> bool {
    text.starts_with("/*")
        && text.ends_with("*/")
        && !text.contains('\n')
        && text[2..text.len() - 2].trim_end().ends_with('=')
}

/// The comments of the tokens from the try block to the end of the statement, as `getOffsetTokens` gives them.
fn comments(context: &Context, tree: Node, block: Node) -> Vec<String> {
    let tokens = super::tokens::tokens(&context.file.text, block.start_byte(), tree.end_byte());
    tokens
        .iter()
        .flat_map(|token| token.comments.iter().map(|(_, text)| text.to_string()))
        .filter(|text| !text.is_empty() && !parameter_comment(text))
        .collect()
}

/// The usages of a catch parameter in its block, renamed.
fn rename(context: &Context, body: Node, name: &str, new_name: &str, mut fix: Fix) -> Fix {
    walk(body, |node| {
        if node.kind() != "identifier" || context.text(node) != name {
            return;
        }
        let up = crate::engine::source::parent(node);
        let named = up.is_some_and(|up| {
            up.child_by_field_name("name")
                .is_some_and(|part| part.id() == node.id())
                || (up.kind() == "field_access"
                    && up
                        .child_by_field_name("field")
                        .is_some_and(|part| part.id() == node.id()))
        });
        if !named
            && matches!(
                context.resolver.binding(node, name),
                Some(crate::java::types::expr::Binding::Local(_))
            )
        {
            fix = std::mem::take(&mut fix).and(node.start_byte(), node.end_byte(), new_name);
        }
    });
    fix
}

/// `tryFailToAssertThrows`: the try statement as an `assertThrows` call, or `None` where it gives no fix.
pub fn try_fail_to_assert_throws(
    context: &Context,
    tree: Node,
    throwing: &[Statement],
    namer: &mut Namer,
) -> Option<Fix> {
    let [clause] = catches(tree)[..] else { return None };
    let block = tree.child_by_field_name("body")?;
    let (last, hoisted) = throwing.split_last()?;
    let parameter = catch_parameter(clause)?;
    let body = clause.child_by_field_name("body")?;
    let caught = super::assert_throws::block_statements(body);
    let resources = tree.child_by_field_name("resources");
    let mut prefix = opening(context, &comments(context, tree, block), resources, hoisted);
    let mut fix = Fix::new();
    if !caught.is_empty() {
        let name = context.text(parameter.child_by_field_name("name")?);
        let new_name = namer.avoid_shadowing(name);
        if new_name != name {
            fix = rename(context, body, name, &new_name, fix);
        }
        let _ = write!(prefix, "var {new_name} = ");
    }
    let exception = context.text(catch_type(parameter)?);
    let _ = write!(prefix, "assertThrows({exception}.class, () -> ");
    let target = thrower(context, last)?;
    let is_expression = is_expression(target);
    if !is_expression {
        prefix.push('{');
    }
    let target_end = if is_expression || last.declarator.is_none() {
        target.end_byte()
    } else {
        last.end()
    };
    fix = fix
        .and(tree.start_byte(), target.start_byte(), prefix)
        .insert(target_end, if is_expression { ")" } else { "});" });
    let suffix = if resources.is_some() { "\n}" } else { "" };
    fix = match caught.as_slice() {
        [] => fix.and(last.end(), tree.end_byte(), suffix),
        [first, ..] => fix.and(last.end(), first.start_byte(), "\n").and(
            caught[caught.len() - 1].end_byte(),
            tree.end_byte(),
            suffix,
        ),
    };
    Some(fix.with_imports())
}

/// What stays before the assertion: the comments, the resources and the statements before the one that throws.
fn opening(context: &Context, comments: &[String], resources: Option<Node>, hoisted: &[Statement]) -> String {
    let mut text = String::new();
    if !comments.is_empty() {
        text.push_str(&comments.join("\n"));
        text.push('\n');
    }
    if let Some(resources) = resources {
        let listed: Vec<&str> = named_children(resources)
            .into_iter()
            .filter(|part| part.kind() == "resource")
            .map(|part| context.text(part))
            .collect();
        let _ = writeln!(text, "try ({}) {{", listed.join("\n"));
    }
    for statement in hoisted {
        text.push_str(&context.file.text[statement.node.start_byte()..statement.end()]);
        text.push('\n');
    }
    text
}

/// The part of the last statement that goes into the lambda: the value, when it is assigned or declared.
fn thrower<'t>(context: &Context, last: &Statement<'t>) -> Option<Node<'t>> {
    let declared = last
        .declarator
        .and_then(|declarator| declarator.child_by_field_name("value"));
    if declared.is_some() {
        return declared;
    }
    let target = match last.node.kind() {
        "expression_statement" => last.node.named_child(0)?,
        _ => last.node,
    };
    let is_assigned = target.kind() == "assignment_expression"
        && target
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "=");
    if is_assigned {
        target.child_by_field_name("right")
    } else {
        Some(target)
    }
}

fn is_expression(target: Node) -> bool {
    let kind = target.kind();
    !kind.ends_with("statement")
        && !kind.ends_with("declaration")
        && kind != "block"
        && !(kind == "switch_expression" && super::reach::is_statement_switch(target))
}

fn is_try(node: Node) -> bool {
    matches!(node.kind(), "try_statement" | "try_with_resources_statement")
}

/// `expressionStatement(staticMethod().anyClass().named("fail"))`.
fn calls_fail(context: &Context, statement: Node) -> bool {
    statement.kind() == "expression_statement"
        && statement.named_child(0).is_some_and(|call| {
            call.kind() == "method_invocation"
                && call
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == "fail")
                && context
                    .resolver
                    .resolve_call(call)
                    .map(|resolved| resolved.method.is_static)
                    .or_else(|| context.resolver.calls_static(call))
                    == Some(true)
        })
}

fn unresolved_fail(context: &Context, statement: Node) -> bool {
    statement.kind() == "expression_statement"
        && statement.named_child(0).is_some_and(|call| {
            call.kind() == "method_invocation"
                && call
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == "fail")
                && context.resolver.resolve_call(call).is_none()
                && context.resolver.calls_static(call).is_none()
        })
}

pub fn try_fail_refactoring(context: &Context, method: Node) {
    let Some(method_body) = method.child_by_field_name("body") else {
        return;
    };
    if !is_test_case(context, method) {
        return;
    }
    let mut namer: Option<Namer> = None;
    let mut tries = Vec::new();
    walk(method_body, |node| {
        if is_try(node) {
            tries.push(node);
        }
    });
    for tree in tries {
        let Some(block) = tree.child_by_field_name("body") else {
            continue;
        };
        let body = javac_statements(block);
        if body.is_empty()
            || named_children(tree).iter().any(|part| part.kind() == "finally_clause")
            || catches(tree).len() != 1
        {
            continue;
        }
        let union = catches(tree)
            .first()
            .and_then(|clause| catch_parameter(*clause))
            .and_then(catch_type)
            .is_some_and(|kind| named_children(kind).len() > 1);
        let last_fails = body
            .last()
            .is_some_and(|last| last.declarator.is_none() && calls_fail(context, last.node));
        if union || !last_fails || context.suppressed("TryFailRefactoring", tree) {
            if !union && body.last().is_some_and(|last| unresolved_fail(context, last.node)) {
                context.hand_back("TryFailRefactoring", tree);
            }
            continue;
        }
        let namer = namer.get_or_insert_with(|| Namer::at(context, method));
        if let Some(fix) = try_fail_to_assert_throws(context, tree, &body[..body.len() - 1], namer) {
            context.report_fixed(
                "TryFailRefactoring",
                tree,
                tree.start_byte(),
                "Prefer assertThrows to try/fail",
                &[fix],
            );
        }
    }
}
