//! RefactorSwitch: an arrow-case switch statement that a return switch (`return switch ...;`) or an assignment switch
//! (`x = switch ...;`) can replace. The check's third rewrite, which only simplifies braces and yields, is off unless the
//! project sets `RefactorSwitch:EnableSimplifySwitch`, and a project that sets any of its options keeps the check on
//! Error Prone, so only the two default analyses are read here.
//!
//! The message shows the first changed line of each fix: `return ` or the assignment put before the switch, or the line of
//! the variable declared just before it that the assignment switch declares instead, with the rewritten cases where they
//! share that line. The engine hands the file back where it cannot tell.
use super::Context;
use super::fixes::Fix;
use super::reach::{
    can_complete_normally, cases, continues_out_of, is_default, is_rule, is_statement_switch, rule_body,
};
use super::refactor_switch_fix::with_cases;
use super::switch_cases::{Removable, default_removable, label_names, labels, statements_of};
use super::switch_fixes::{
    Answer, assignment_of, combinable, parenthesized_target, rendered_declaration, same_symbol, value_of, written_type,
};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, named_children, parent};
use tree_sitter::Node;

const CHECK: &str = "RefactorSwitch";
const MESSAGE: &str = "This switch can be refactored to be more readable";
/// `SourceVersion.supportsPatternMatchingSwitch`: the check does nothing below this source level.
const FIRST_LEVEL: u32 = 21;

/// `CaseQualifications`.
#[derive(Clone, Copy, PartialEq)]
enum Qualify {
    Nothing,
    All,
    Some,
}

/// `analyzeCaseForReturnSwitch`: every case ends in `return` or `throw`, and the first `return` has a value.
fn return_case(previous: Qualify, statements: &[Node]) -> Qualify {
    let Some(last) = statements.last() else {
        return Qualify::Some;
    };
    match last.kind() {
        "throw_statement" => previous,
        "return_statement" if previous != Qualify::Nothing => previous,
        "return_statement" if value_of(*last).is_some() => Qualify::All,
        _ => Qualify::Some,
    }
}

/// `AssignmentSwitchAnalysisState`: the first assignment's target and operator, which the others must match.
struct Assigned<'t> {
    qualify: Qualify,
    target: Option<Node<'t>>,
    operator: Option<&'t str>,
    /// A target that may or may not be the first one's symbol was taken to be.
    unsure: bool,
}

/// `analyzeCaseForAssignmentSwitch`: every case is one `throw` or one assignment of the same symbol the same way.
fn assignment_case<'t>(context: &'t Context, state: &mut Assigned<'t>, statements: &[Node<'t>]) {
    let [statement] = statements else {
        state.qualify = Qualify::Some;
        return;
    };
    if statement.kind() == "throw_statement" {
        return;
    }
    state.unsure |= parenthesized_target(context, *statement);
    let Some((target, operator)) = assignment_of(context, *statement) else {
        state.qualify = Qualify::Some;
        return;
    };
    let same_operator = state.operator.is_none_or(|first| first == operator);
    let same_target = state
        .target
        .map_or(Answer::Yes, |first| same_symbol(context, first, target));
    if same_operator && same_target != Answer::No {
        state.unsure |= same_target == Answer::Maybe;
        if state.qualify == Qualify::Nothing {
            state.qualify = Qualify::All;
        }
    } else {
        state.qualify = Qualify::Some;
    }
    state.operator.get_or_insert(operator);
    state.target.get_or_insert(target);
}

fn has_pattern(case: Node) -> bool {
    labels(case).into_iter().any(|label| {
        named_children(label)
            .iter()
            .any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern"))
    })
}

/// Whether the switch is inside another switch, a statement or an expression: Error Prone leaves those alone.
fn inside_switch(node: Node) -> bool {
    ancestor(node, &["switch_expression"]).is_some()
}
pub fn refactor_switch(context: &Context, node: Node) {
    if node.tag() != "switch_expression"
        || !is_statement_switch(node)
        || context.resolver.index.source_level < FIRST_LEVEL
        || inside_switch(node)
    {
        return;
    }
    let all = cases(node);
    if all.iter().any(|case| !is_rule(*case)) {
        return;
    }
    let mut returned = Qualify::Nothing;
    let mut assigned = Assigned {
        qualify: Qualify::Nothing,
        target: None,
        operator: None,
        unsure: false,
    };
    for case in &all {
        let statements = statements_of(*case);
        returned = return_case(returned, &statements);
        assignment_case(context, &mut assigned, &statements);
    }
    let (returns, assigns) = (returned == Qualify::All, assigned.qualify == Qualify::All);
    if !(returns || assigns) || continues_out_of(context, node) {
        return;
    }
    let has_default = all.iter().any(|case| is_default(context, *case));
    let covers = || covers_enum(context, node, &all);
    // The assignment switch must be exhaustive, which a default, a pattern or an enum covered in full makes it.
    let assignment = if !assigns {
        Answer::No
    } else {
        let is_exhaustive = has_default || all.iter().any(|case| has_pattern(*case));
        let exhaustive = if is_exhaustive { Answer::Yes } else { covers() };
        match exhaustive {
            Answer::Yes if assigned.unsure => Answer::Maybe,
            exhaustive => exhaustive,
        }
    };
    let completes = |case: &Node| rule_body(*case).is_none_or(|body| can_complete_normally(context, body));
    // A return switch needs a switch that cannot complete normally, or an enum covered in full whose cases cannot.
    let returning = if !returns || !can_complete_normally(context, node) {
        Answer::of(returns)
    } else if all.iter().any(completes) {
        Answer::No
    } else {
        covers()
    };
    if assignment == Answer::No && returning == Answer::No {
        return;
    }
    let removes_default = if has_default { covers() } else { Answer::No };
    if assignment == Answer::Maybe
        || returning == Answer::Maybe
        || removes_default == Answer::Maybe
        || code_after_one_line(context, node, returning)
    {
        context.hand_back(CHECK, node);
        return;
    }
    let assigned = if assignment == Answer::Yes {
        assigned.target.zip(assigned.operator)
    } else {
        None
    };
    match fixes(
        context,
        node,
        &all,
        returning == Answer::Yes,
        assigned,
        removes_default == Answer::Yes,
    ) {
        Ok(found) => context.report_fixed(CHECK, node, node.start_byte(), MESSAGE, &found),
        Err(()) => context.hand_back(CHECK, node),
    }
}

/// Whether the cases name every constant of the enum switched on.
fn covers_enum(context: &Context, node: Node, all: &[Node]) -> Answer {
    let condition = node.child_by_field_name("condition");
    let Some(selector) = condition.and_then(|condition| condition.named_child(0)) else {
        return Answer::Maybe;
    };
    match default_removable(context, selector, &label_names(context, all)) {
        Removable::Yes => Answer::Yes,
        Removable::No => Answer::No,
        Removable::Unknown => Answer::Maybe,
    }
}

/// A return switch written on one line with statements after it in an enclosing block: the fix also deletes what
/// becomes unreachable, up to the end of the block, which the engine does not work out.
fn code_after_one_line(context: &Context, node: Node, returning: Answer) -> bool {
    if returning != Answer::Yes || context.text(node).contains(['\n', '\r']) {
        return false;
    }
    let mut inner = node;
    let mut above = parent(node);
    while let Some(at) = above {
        if matches!(
            at.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        ) {
            return false;
        }
        let statement = |part: &Node| part.is_named() && !matches!(part.kind(), "line_comment" | "block_comment");
        if matches!(at.kind(), "block" | "constructor_body")
            && children(at)
                .iter()
                .any(|part| part.start_byte() >= inner.end_byte() && (statement(part) || part.kind() == ";"))
        {
            return true;
        }
        inner = at;
        above = parent(at);
    }
    false
}

/// The fixes `convertToReturnSwitch` and `convertToAssignmentSwitch` make.
fn fixes(
    context: &Context,
    node: Node,
    all: &[Node],
    returning: bool,
    assigned: Option<(Node, &str)>,
    removes_default: bool,
) -> Result<Vec<Fix>, ()> {
    let start = node.start_byte();
    let variants: &[bool] = if removes_default { &[false, true] } else { &[false] };
    let mut found = Vec::new();
    if returning {
        for removing in variants {
            found.push(with_cases(context, node, all, true, *removing, Fix::new().insert(start, "return ")).ok_or(())?);
        }
    }
    if let Some((target, operator)) = assigned {
        let assignment = format!("{} {operator} ", context.text(target));
        let base = match combinable(context, node, target, true)? {
            Some((declaration, declarator)) => {
                let written = written_type(context, declaration).ok_or(())?;
                let declared = format!(
                    "{} {assignment}",
                    rendered_declaration(context, declaration, declarator, written)
                );
                Fix::new()
                    .delete(declaration.start_byte(), declaration.end_byte())
                    .insert(start, declared)
            }
            None => Fix::new().insert(start, assignment),
        };
        for removing in variants {
            found.push(with_cases(context, node, all, false, *removing, base.clone()).ok_or(())?);
        }
    }
    Ok(found)
}
