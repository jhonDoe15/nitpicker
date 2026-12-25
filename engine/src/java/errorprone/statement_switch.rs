//! StatementSwitchToExpressionSwitch: a colon-case statement switch that an arrow switch can replace. Error Prone offers
//! a return switch, an assignment switch and the direct conversion, each again without a `default` that an enum makes
//! needless. Its message shows the first changed line of each fix, which is all the engine prints of them.
use super::Context;
use super::fixes::Fix;
use super::reach::{can_complete_normally, cases, is_default, is_rule};
use super::switch_cases::{Removable, default_removable, label_names, labels, statements_of};
use super::switch_fixes::{
    Answer, assignment_of, combinable, parenthesized_target, rendered_declaration, same_symbol, value_of, written_type,
};
use super::switch_hoist::{Hoisting, blocks_direct, hoisting, rendered};
use super::switches::is_statement;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{named_children, parent};
use tree_sitter::Node;

const CHECK: &str = "StatementSwitchToExpressionSwitch";
const MESSAGE: &str = "This statement switch can be converted to a new-style arrow switch";

/// `CaseQualifications`.
#[derive(Clone, Copy, PartialEq)]
enum Qualify {
    Nothing,
    All,
    Some,
}

#[derive(Clone, Copy, PartialEq)]
enum FallThrough {
    Never,
    Maybe,
    Always,
}

pub fn has_null(case: Node) -> bool {
    labels(case)
        .into_iter()
        .any(|label| named_children(label).iter().any(|part| part.kind() == "null_literal"))
}

/// `analyzeCaseForReturnSwitch`.
fn return_case(previous: Qualify, statements: &[Node], last: bool) -> Qualify {
    let Some((final_statement, rest)) = statements.split_last() else {
        return if last { Qualify::Some } else { previous };
    };
    if !rest.iter().all(|statement| statement.kind() == "expression_statement") {
        return Qualify::Some;
    }
    match final_statement.kind() {
        "throw_statement" => previous,
        "return_statement" if previous != Qualify::Nothing => previous,
        "return_statement" if value_of(*final_statement).is_some() => Qualify::All,
        _ => Qualify::Some,
    }
}

/// `AssignmentSwitchAnalysisState`: the first assignment's target and operator, which the others must match.
struct Assigned<'t> {
    qualify: Qualify,
    target: Option<Node<'t>>,
    operator: Option<&'t str>,
    unsure: bool,
}

/// `analyzeCaseForAssignmentSwitch`: one assignment or `throw`, alone or before an unlabelled `break`.
fn assignment_case<'t>(context: &'t Context, state: &mut Assigned<'t>, statements: &[Node<'t>], last: bool) {
    let Some(first) = statements.first() else {
        if last {
            state.qualify = Qualify::Some;
        }
        return;
    };
    let unlabelled_break =
        |at: Option<&Node>| at.is_some_and(|next| next.kind() == "break_statement" && named_children(*next).is_empty());
    if !matches!(first.kind(), "throw_statement" | "expression_statement")
        || !(statements.len() == 1 || unlabelled_break(statements.get(1)))
    {
        state.qualify = Qualify::Some;
        return;
    }
    if first.kind() == "throw_statement" {
        return;
    }
    state.unsure |= parenthesized_target(context, *first);
    let found = assignment_of(context, *first);
    let operator_ok = found.is_some_and(|(_, operator)| state.operator.is_none_or(|known| known == operator));
    let reference = match (state.target, found) {
        (_, None) => Answer::No,
        (None, Some(_)) => Answer::Yes,
        (Some(known), Some((target, _))) => same_symbol(context, known, target),
    };
    if operator_ok && reference != Answer::No {
        state.unsure |= reference == Answer::Maybe;
        if state.qualify == Qualify::Nothing {
            state.qualify = Qualify::All;
        }
    } else {
        state.qualify = Qualify::Some;
    }
    if let Some((target, operator)) = found {
        state.operator.get_or_insert(operator);
        state.target.get_or_insert(target);
    }
}

/// What `analyzeSwitchTree` finds, as the fixes to offer, or `Err` where the engine cannot tell.
fn fixes(context: &Context, node: Node, all: &[Node]) -> Result<Vec<Fix>, ()> {
    let level = context.resolver.index.source_level;
    let mut grouped = vec![false; all.len()];
    let mut null_case = vec![false; all.len()];
    let (mut definite, mut has_default) = (true, false);
    let mut returned = Qualify::Nothing;
    let mut assigned = Assigned {
        qualify: Qualify::Nothing,
        target: None,
        operator: None,
        unsure: false,
    };
    for (at, case) in all.iter().enumerate() {
        let (default, null) = (is_default(context, *case), has_null(*case));
        null_case[at] = null;
        has_default |= default;
        let previous_grouped = at > 0 && grouped[at - 1];
        let previous_null = at > 0 && null_case[at - 1];
        if (previous_grouped && null)
            || (previous_grouped && previous_null && !default)
            || (previous_null && default && level < 21)
        {
            return Ok(Vec::new());
        }
        let last = at + 1 == all.len();
        let statements = statements_of(*case);
        let fall = match statements.last() {
            None => {
                grouped[at] = !last;
                FallThrough::Always
            }
            Some(end) if last || !can_complete_normally(context, *end) => FallThrough::Never,
            Some(_) => FallThrough::Maybe,
        };
        definite &= match (default, last) {
            (true, true) => previous_null || !previous_grouped,
            (true, false) => (previous_null || !previous_grouped) && fall == FallThrough::Never,
            (false, _) => fall != FallThrough::Maybe,
        };
        returned = return_case(returned, &statements, last);
        assignment_case(context, &mut assigned, &statements, last);
    }
    if !definite {
        return Ok(Vec::new());
    }
    let hoisted = match hoisting(context, node, all) {
        Hoisting::Hoist(hoisted) => hoisted,
        Hoisting::Conflict => return Ok(Vec::new()),
        Hoisting::Unsure => return Err(()),
    };
    let wants_expression = hoisted.is_empty() && (returned == Qualify::All || assigned.qualify == Qualify::All);
    let covered = if has_default || wants_expression {
        let condition = node
            .child_by_field_name("condition")
            .and_then(|condition| condition.named_child(0))
            .ok_or(())?;
        match default_removable(context, condition, &label_names(context, all)) {
            Removable::Yes => true,
            Removable::No => false,
            Removable::Unknown => return Err(()),
        }
    } else {
        false
    };
    let exhaustive = has_default || covered;
    let removes_default = has_default && covered;
    let returns = hoisted.is_empty() && returned == Qualify::All && exhaustive;
    let assigns = hoisted.is_empty() && assigned.qualify == Qualify::All && exhaustive;
    if assigns && assigned.unsure {
        return Err(());
    }
    let direct = !blocks_direct(context, &hoisted).ok_or(())?;
    let expression = context.text(node.child_by_field_name("condition").ok_or(())?);
    let (start, end) = (node.start_byte(), node.end_byte());
    let mut found = Vec::new();
    let mut offer = |fix: Fix| {
        found.push(fix.clone());
        if removes_default {
            found.push(fix);
        }
    };
    if returns {
        offer(Fix::replace(start, end, format!("return switch {expression} {{\n")));
    }
    if let (true, Some(target), Some(operator)) = (assigns, assigned.target, assigned.operator) {
        let assignment = format!("{} {operator} switch {expression} {{\n", context.text(target));
        offer(match combinable(context, node, target, false)? {
            Some((declaration, declarator)) => {
                let written = written_type(context, declaration).ok_or(())?;
                let declared = format!(
                    "{} {assignment}",
                    rendered_declaration(context, declaration, declarator, written)
                );
                Fix::new()
                    .delete(declaration.start_byte(), declaration.end_byte())
                    .and(start, end, declared)
            }
            None => Fix::replace(start, end, assignment),
        });
    }
    if direct {
        let hoisted_text = rendered(context, node, &hoisted).ok_or(())?;
        offer(Fix::replace(
            start,
            end,
            format!("{hoisted_text}switch {expression} {{\n"),
        ));
    }
    Ok(found)
}

pub fn statement_switch_to_expression_switch(context: &Context, node: Node) {
    if node.tag() != "switch_expression" || !is_statement(node) || context.resolver.index.source_level < 14 {
        return;
    }
    let all = cases(node);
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
    match fixes(context, node, &all) {
        Ok(found) if found.is_empty() => {}
        Ok(found) => context.report_fixed(CHECK, node, node.start_byte(), MESSAGE, &found),
        Err(()) => context.hand_back(CHECK, node),
    }
}
