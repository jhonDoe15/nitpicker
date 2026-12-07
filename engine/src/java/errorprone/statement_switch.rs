//! StatementSwitchToExpressionSwitch, direct conversion only: a colon-case statement switch that an arrow-case switch
//! can replace one case at a time. Error Prone also offers a return switch and an assignment switch, hoists variables
//! that cases declare, and reads pattern and `null` labels; the engine hands the file back to Error Prone wherever one
//! of those could apply, so what it reports is what Error Prone reports.
use super::fixes::Fix;
use super::reach::{can_complete_normally, cases, is_default, is_rule};
use super::switch_cases::{default_removable, label_names, labels, statements_of, Removable};
use super::switches::is_statement;
use super::Context;
use crate::engine::source::{named_children, parent};
use tree_sitter::Node;

const CHECK: &str = "StatementSwitchToExpressionSwitch";
const MESSAGE: &str = "This statement switch can be converted to a new-style arrow switch";

/// A case label Error Prone reads in ways the engine does not follow: a pattern, a guard or `null`.
fn has_pattern_or_null(case: Node) -> bool {
    labels(case).into_iter().any(|label| named_children(label).iter().any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern" | "guard" | "null_literal")))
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
