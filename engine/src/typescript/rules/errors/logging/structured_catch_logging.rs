use super::caught::{Catch, ERROR_FIELD, has_caught_argument, has_error_field, is_caught_value, is_logger_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::support::view::Value;
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use std::collections::HashMap;

const RULE: &str = "structured-catch-logging";
const ERROR_MESSAGE: &str = "Log a caught value as logger.<level>({ err: error, ...context }, message).";
const VALUE_MESSAGE: &str = "Pass the caught value itself to the logger, for example logger.error('message', error), not its message or a template string.";
const EITHER_MESSAGE: &str = "Log a caught value as logger.<level>({ err: error, ...context }, message), or pass the caught value itself, for example logger.error('message', error).";

/// The shapes the project logger reads, from the per-file fact; the JS default (`err-field`) when it is missing or empty.
fn shapes(context: &Context) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for shape in context
        .setting("structured-catch-logging.logger-shapes")
        .unwrap_or("")
        .split(',')
        .filter(|shape| !shape.is_empty())
    {
        if !found.iter().any(|kept| kept == shape) {
            found.push(shape.to_string());
        }
    }
    if found.is_empty() {
        found.push(ERROR_FIELD.to_string());
    }
    found
}

fn is_message(node: Node) -> bool {
    let string =
        node.is("Literal") && matches!(node.get("value"), Value::Text(..)) && !node.has("regex") && !node.has("bigint");
    string || node.is("TemplateLiteral")
}

/// `catchLoggingFix`: `logger.x(message, error)` or `logger.x(error, message)` as `logger.x({ err: error }, message)`.
fn catch_logging_fix(context: &Context, call: Node, state: &Catch) -> Option<Edit> {
    let arguments = call.list("arguments");
    let [Some(first), Some(second)] = arguments.as_slice() else {
        return None;
    };
    if has_comment_in(context, call.start(), call.end()) {
        return None;
    }
    let (caught, message) = if is_caught_value(Some(*first), state) {
        (*first, *second)
    } else {
        (*second, *first)
    };
    let text = format!("{{ err: {} }}, {}", text_of(context, caught), text_of(context, message));
    (is_caught_value(Some(caught), state) && is_message(message))
        .then(|| Edit::replace(first.start(), second.end(), text))
}

fn declared(context: &Context) -> HashMap<u32, Vec<SymbolId>> {
    let mut found = HashMap::new();
    for node in context.semantic.nodes().iter() {
        match node.kind() {
            AstKind::CatchClause(clause) => {
                let symbols = clause
                    .param
                    .iter()
                    .flat_map(|param| param.pattern.get_binding_identifiers());
                found.insert(
                    clause.span.start,
                    symbols.filter_map(|binding| binding.symbol_id.get()).collect(),
                );
            }
            AstKind::VariableDeclarator(declarator) => {
                let symbols = declarator
                    .id
                    .get_binding_identifiers()
                    .into_iter()
                    .filter_map(|binding| binding.symbol_id.get());
                found.insert(declarator.span.start, symbols.collect());
            }
            _ => {}
        }
    }
    found
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let shapes = shapes(context);
    let message = match (shapes.len(), shapes[0].as_str()) {
        (1, ERROR_FIELD) => ERROR_MESSAGE,
        (1, _) => VALUE_MESSAGE,
        _ => EITHER_MESSAGE,
    };
    let declared = declared(context);
    let mut stack: Vec<(Node, Catch)> = Vec::new();
    let mut reports: Vec<(u32, u32, Fixes)> = Vec::new();
    for node in view.nodes() {
        while stack.last().is_some_and(|(clause, _)| !clause.contains(node)) {
            stack.pop();
        }
        match node.kind() {
            "CatchClause" => {
                let variables = declared.get(&node.start()).cloned().unwrap_or_default();
                stack.push((node, Catch::new(scopes, &variables)));
            }
            "VariableDeclarator" => {
                let Some((_, state)) = stack.last_mut() else { continue };
                let init = node.node("init");
                let id = node.node("id").filter(|id| id.is("Identifier"));
                if let (Some(id), Some(init)) = (id, init) {
                    state
                        .initializers
                        .insert(id.name().unwrap_or_default().to_string(), init);
                }
                let symbols = declared.get(&node.start()).cloned().unwrap_or_default();
                if init.is_some_and(|init| state.references_caught(init)) {
                    state.add_variables(scopes, &symbols);
                }
                if is_caught_value(init, state) {
                    state.add_caught(scopes, &symbols);
                }
            }
            "CallExpression" => {
                let Some((_, state)) = stack.last() else { continue };
                if !is_logger_call(node) || !state.references_caught(node) {
                    continue;
                }
                let accepted = shapes.iter().any(|shape| {
                    if shape == ERROR_FIELD {
                        has_error_field(node, state)
                    } else {
                        has_caught_argument(node, state)
                    }
                });
                if !accepted {
                    let only_error_field = shapes.len() == 1 && shapes[0] == ERROR_FIELD;
                    let fix = if only_error_field {
                        catch_logging_fix(context, node, state)
                    } else {
                        None
                    };
                    reports.push((node.start(), node.end(), Fixes::fix(fix.into_iter().collect())));
                }
            }
            _ => {}
        }
    }
    for (start, end, fixes) in reports {
        context.report_fixing(RULE, (start, Some(end)), message.to_string(), &fixes);
    }
}
