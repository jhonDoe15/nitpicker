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
    let Some(found) = Cases::of(context, all) else {
        return Ok(Vec::new());
    };
    let hoisted = match hoisting(context, node, all) {
        Hoisting::Hoist(hoisted) => hoisted,
        Hoisting::Conflict => return Ok(Vec::new()),
        Hoisting::Unsure => return Err(()),
    };
    let returns = hoisted.is_empty() && found.returned == Qualify::All;
    let assigns = hoisted.is_empty() && found.assigned.qualify == Qualify::All;
    let covered = (found.has_default || returns || assigns) && is_covered(context, node, all)?;
    let exhaustive = found.has_default || covered;
    if assigns && exhaustive && found.assigned.unsure {
        return Err(());
    }
    let direct = !blocks_direct(context, &hoisted).ok_or(())?;
    let expression = context.text(node.child_by_field_name("condition").ok_or(())?);
    let (start, end) = (node.start_byte(), node.end_byte());
    let mut offered = Vec::new();
    if returns && exhaustive {
        offered.push(Fix::replace(start, end, format!("return switch {expression} {{\n")));
    }
    if assigns && exhaustive {
        offered.extend(assignment_fix(context, node, &found.assigned, expression)?);
    }
    if direct {
        let hoisted = rendered(context, node, &hoisted).ok_or(())?;
        offered.push(Fix::replace(start, end, format!("{hoisted}switch {expression} {{\n")));
    }
    // Each fix is offered again without the `default`, where the labels cover every value.
    let times = if found.has_default && covered { 2 } else { 1 };
    let twice = |fix| std::iter::repeat_n(fix, times);
    Ok(offered.into_iter().flat_map(twice).collect())
}

/// What the cases of a switch say together.
struct Cases<'t> {
    has_default: bool,
    returned: Qualify,
    assigned: Assigned<'t>,
}

impl<'t> Cases<'t> {
    /// `None` when the cases cannot become arrows: one may fall into the next, or `null` stands with others.
    fn of(context: &'t Context, all: &[Node<'t>]) -> Option<Self> {
        let level = context.resolver.index.source_level;
        let mut found = Self {
            has_default: false,
            returned: Qualify::Nothing,
            assigned: Assigned {
                qualify: Qualify::Nothing,
                target: None,
                operator: None,
                unsure: false,
            },
        };
        let mut definite = true;
        let (mut previous_grouped, mut previous_null) = (false, false);
        for (at, case) in all.iter().enumerate() {
            let (default, null) = (is_default(context, *case), has_null(*case));
            if previous_grouped && (null || previous_null && !default) || previous_null && default && level < 21 {
                return None;
            }
            let last = at + 1 == all.len();
            let statements = statements_of(*case);
            let fall = fall_through(context, &statements, last);
            definite &= if default {
                (previous_null || !previous_grouped) && (last || fall == FallThrough::Never)
            } else {
                fall != FallThrough::Maybe
            };
            found.has_default |= default;
            found.returned = return_case(found.returned, &statements, last);
            assignment_case(context, &mut found.assigned, &statements, last);
            (previous_grouped, previous_null) = (statements.is_empty() && !last, null);
        }
        definite.then_some(found)
    }
}

fn fall_through(context: &Context, statements: &[Node], last: bool) -> FallThrough {
    match statements.last() {
        None => FallThrough::Always,
        Some(end) if last || !can_complete_normally(context, *end) => FallThrough::Never,
        Some(_) => FallThrough::Maybe,
    }
}

/// Whether the labels cover every value of the selector.
fn is_covered(context: &Context, node: Node, all: &[Node]) -> Result<bool, ()> {
    let condition = node
        .child_by_field_name("condition")
        .and_then(|condition| condition.named_child(0))
        .ok_or(())?;
    match default_removable(context, condition, &label_names(context, all)) {
        Removable::Yes => Ok(true),
        Removable::No => Ok(false),
        Removable::Unknown => Err(()),
    }
}

/// The switch as the value of one assignment, joined with the declaration before it where they can be one.
fn assignment_fix(context: &Context, node: Node, assigned: &Assigned, expression: &str) -> Result<Option<Fix>, ()> {
    let (Some(target), Some(operator)) = (assigned.target, assigned.operator) else {
        return Ok(None);
    };
    let (start, end) = (node.start_byte(), node.end_byte());
    let assignment = format!("{} {operator} switch {expression} {{\n", context.text(target));
    let Some((declaration, declarator)) = combinable(context, node, target, false)? else {
        return Ok(Some(Fix::replace(start, end, assignment)));
    };
    let written = written_type(context, declaration).ok_or(())?;
    let declared = rendered_declaration(context, declaration, declarator, written);
    let fix = Fix::new().delete(declaration.start_byte(), declaration.end_byte()).and(
        start,
        end,
        format!("{declared} {assignment}"),
    );
    Ok(Some(fix))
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
