//! StatementSwitchToExpressionSwitch, direct conversion only: a colon-case statement switch that an arrow-case switch
//! can replace one case at a time. Error Prone also offers a return switch and an assignment switch, hoists variables
//! that cases declare, and reads pattern and `null` labels; the engine hands the file back to Error Prone wherever one
//! of those could apply, so what it reports is what Error Prone reports.
use super::fixes::Fix;
use super::reach::{can_complete_normally, case_statements, cases, is_default, is_rule};
use super::switches::is_statement;
use super::Context;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::{flag, Type};
use tree_sitter::Node;

const CHECK: &str = "StatementSwitchToExpressionSwitch";
const MESSAGE: &str = "This statement switch can be converted to a new-style arrow switch";

/// `getStatements`: the statements of a case with a colon, a lone block case giving the statements inside it.
fn statements_of(case: Node) -> Vec<Node> {
    let statements = case_statements(case);
    match statements.as_slice() {
        [only] if only.kind() == "block" => children(*only).into_iter().filter(|part| part.is_named() && !matches!(part.kind(), "line_comment" | "block_comment") || part.kind() == ";").collect(),
        _ => statements,
    }
}

fn labels(case: Node) -> Vec<Node> {
    children(case).into_iter().filter(|part| part.kind() == "switch_label").collect()
}

/// A case label Error Prone reads in ways the engine does not follow: a pattern, a guard or `null`.
fn has_pattern_or_null(case: Node) -> bool {
    labels(case).into_iter().any(|label| named_children(label).iter().any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern" | "guard" | "null_literal")))
}

/// The names that the case labels spell: `ASTHelpers.getSymbol` of each label expression.
fn label_names<'t>(context: &'t Context, all: &[Node]) -> Vec<&'t str> {
    let mut names = Vec::new();
    for label in all.iter().flat_map(|case| labels(*case)) {
        for part in named_children(label) {
            if matches!(part.kind(), "identifier" | "field_access") {
                let text = context.text(part);
                names.push(text.rsplit('.').next().unwrap_or(text).trim());
            }
        }
    }
    names
}

enum Removable {
    Yes,
    No,
    /// The selector is not a type whose constants the engine can list.
    Unknown,
}

/// `isSwitchExhaustiveWithoutDefault`: the selector is an enum whose constants all have a label.
fn default_removable(context: &Context, selector: Node, names: &[&str]) -> Removable {
    match context.resolver.type_of(selector) {
        Some(Type::Primitive(_) | Type::Array(_)) => Removable::No,
        Some(Type::Class(name, _)) => {
            let Some(info) = context.resolver.index.get(&name) else { return Removable::Unknown };
            let Some(count) = info.enum_constants else { return Removable::No };
            let constants: Vec<&str> = info.fields.iter().filter(|field| field.flags & flag::ENUM != 0).map(|field| field.name.as_str()).collect();
            if constants.len() != count as usize {
                return Removable::Unknown;
            }
            if constants.iter().all(|constant| names.contains(constant)) { Removable::Yes } else { Removable::No }
        }
        _ => Removable::Unknown,
    }
}

/// Whether every non-empty case ends in `return` or `throw` after expression statements: a return switch could apply.
fn return_shaped(all: &[Node]) -> bool {
    all.iter().enumerate().all(|(at, case)| {
        let statements = statements_of(*case);
        match statements.split_last() {
            None => at + 1 < all.len(),
            Some((last, rest)) => rest.iter().all(|statement| statement.kind() == "expression_statement") && matches!(last.kind(), "return_statement" | "throw_statement"),
        }
    })
}

/// Whether every non-empty case is one assignment or `throw`, with an unlabelled `break` after it: an assignment switch could apply.
fn assignment_shaped(all: &[Node]) -> bool {
    all.iter().enumerate().all(|(at, case)| {
        let statements = statements_of(*case);
        let Some(first) = statements.first() else { return at + 1 < all.len() };
        let single_or_break = statements.len() == 1 || statements.get(1).is_some_and(|next| next.kind() == "break_statement" && named_children(*next).is_empty());
        let shape = match first.kind() {
            "throw_statement" => true,
            "expression_statement" => named_children(*first).first().is_some_and(|expression| expression.kind() == "assignment_expression"),
            _ => false,
        };
        shape && single_or_break
    })
}

pub fn statement_switch_to_expression_switch(context: &Context, node: Node) {
    if node.kind() != "switch_expression" || !is_statement(node) || context.resolver.index.source_level < 14 {
        return;
    }
    let all = cases(node);
    // A switch nested in a statement switch gets no fixes, and neither does one with an arrow case.
    let mut outer = parent(node);
    while let Some(above) = outer {
        if above.kind() == "switch_expression" && is_statement(above) {
            return;
        }
        outer = parent(above);
    }
    if all.is_empty() || all.iter().any(|case| is_rule(*case)) {
        return;
    }
    if all.iter().any(|case| has_pattern_or_null(*case)) {
        context.hand_back(CHECK, node);
        return;
    }
    let mut convertible = true;
    let mut has_default = false;
    let mut declares = false;
    for (at, case) in all.iter().enumerate() {
        let default = is_default(context, *case);
        has_default |= default;
        let last = at + 1 == all.len();
        let statements = statements_of(*case);
        declares |= statements.iter().any(|statement| statement.kind() == "local_variable_declaration");
        // A case with no statements runs into the next one; the last case has nothing after it to run into.
        let ends = statements.last().is_some_and(|statement| !can_complete_normally(context, *statement));
        let previous_grouped = at > 0 && statements_of(all[at - 1]).is_empty();
        convertible &= match (default, last) {
            (true, true) => !previous_grouped,
            (true, false) => !previous_grouped && ends,
            (false, true) => true,
            (false, false) => ends || statements.is_empty(),
        };
    }
    if !convertible {
        return;
    }
    if declares || return_shaped(&all) || assignment_shaped(&all) {
        context.hand_back(CHECK, node);
        return;
    }
    let Some(condition) = node.child_by_field_name("condition") else { return };
    let first = format!("switch {} {{\n", context.text(condition));
    let direct = Fix::replace(node.start_byte(), node.end_byte(), first);
    let mut fixes = vec![direct.clone()];
    if has_default {
        let Some(selector) = condition.named_child(0) else { return };
        match default_removable(context, selector, &label_names(context, &all)) {
            Removable::Yes => fixes.push(direct),
            Removable::No => {}
            Removable::Unknown => {
                context.hand_back(CHECK, node);
                return;
            }
        }
    }
    context.report_fixed(CHECK, node, node.start_byte(), MESSAGE, &fixes);
}
