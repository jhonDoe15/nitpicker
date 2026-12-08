//! RefactorSwitch: an arrow-case switch statement that a return switch (`return switch ...;`) or an assignment switch
//! (`x = switch ...;`) can replace. The check's third rewrite, which only simplifies braces and yields, is off unless the
//! project sets `RefactorSwitch:EnableSimplifySwitch`, and a project that sets any of its options keeps the check on
//! Error Prone, so only the two default analyses are read here.
//!
//! The engine decides whether Error Prone would report the switch and hands the file back when it would, or when the
//! engine cannot tell: Error Prone prints the fixes (their text depends on comments and on the variable declared before
//! the switch). A switch the analyses reject is silent, as it is on Error Prone.
use super::reach::{can_complete_normally, cases, continues_out_of, is_default, is_rule, is_statement_switch, rule_body};
use super::switch_cases::{default_removable, label_names, labels, statements_of, Removable};
use super::Context;
use crate::engine::source::{named_children, parent};
use tree_sitter::Node;

const CHECK: &str = "RefactorSwitch";
/// `SourceVersion.supportsPatternMatchingSwitch`: the check does nothing below this source level.
const FIRST_LEVEL: u32 = 21;

/// What the engine knows about a condition of Error Prone's analysis.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Yes,
    No,
    Maybe,
}

impl Answer {
    fn of(value: bool) -> Answer {
        if value { Answer::Yes } else { Answer::No }
    }
}

/// `CaseQualifications`.
#[derive(Clone, Copy, PartialEq)]
enum Qualify {
    Nothing,
    All,
    Some,
}

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The first part of a statement that is not a comment: the expression of an expression statement or a `return`.
fn value_of(statement: Node) -> Option<Node> {
    named_children(statement).into_iter().find(|part| !is_comment(*part))
}

/// `analyzeCaseForReturnSwitch`: every case ends in `return` or `throw`, and the first `return` has a value.
fn return_case(previous: Qualify, statements: &[Node]) -> Qualify {
    let Some(last) = statements.last() else { return Qualify::Some };
    match last.kind() {
        "throw_statement" => previous,
        "return_statement" if previous != Qualify::Nothing => previous,
        "return_statement" if value_of(*last).is_some() => Qualify::All,
        _ => Qualify::Some,
    }
}

/// What an assignment target is to `ASTHelpers.getSymbol`: a name or a field access has one symbol, an array element none.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Name,
    Selected,
    Indexed,
    Other,
}

struct Target<'t> {
    shape: Shape,
    /// The name the symbol has: the last name of the target.
    last: &'t str,
    text: &'t str,
}

fn target_of<'t>(context: &'t Context, left: Node) -> Target<'t> {
    let text = context.text(left).trim();
    let shape = match left.kind() {
        "identifier" => Shape::Name,
        "field_access" => Shape::Selected,
        "array_access" => Shape::Indexed,
        _ => Shape::Other,
    };
    Target { shape, last: text.rsplit('.').next().unwrap_or(text).trim(), text }
}

/// `isCompatibleWithFirstAssignment`: both targets have the same symbol.
fn same_symbol(first: &Target, other: &Target) -> Answer {
    match (first.shape, other.shape) {
        (Shape::Indexed, _) | (_, Shape::Indexed) => Answer::No,
        (Shape::Other, _) | (_, Shape::Other) => Answer::Maybe,
        _ if first.last != other.last => Answer::No,
        (Shape::Name, Shape::Name) => Answer::Yes,
        (Shape::Selected, Shape::Selected) if first.text == other.text => Answer::Yes,
        _ => Answer::Maybe,
    }
}

/// `AssignmentSwitchAnalysisState`: the first assignment's target and operator, which the others must match.
struct Assigned<'t> {
    qualify: Qualify,
    target: Option<Target<'t>>,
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
    let assignment = if statement.kind() == "expression_statement" { value_of(*statement).filter(|expression| expression.kind() == "assignment_expression") } else { None };
    let Some(assignment) = assignment else {
        state.qualify = Qualify::Some;
        return;
    };
    let (Some(left), Some(operator)) = (assignment.child_by_field_name("left"), assignment.child_by_field_name("operator")) else {
        state.qualify = Qualify::Some;
        return;
    };
    let target = target_of(context, left);
    let operator = context.text(operator).trim();
    let same_operator = state.operator.is_none_or(|first| first == operator);
    let same_target = state.target.as_ref().map_or(Answer::Yes, |first| same_symbol(first, &target));
    if same_operator && same_target != Answer::No {
        state.unsure |= same_target == Answer::Maybe;
        if state.qualify == Qualify::Nothing {
            state.qualify = Qualify::All;
        }
    } else {
        state.qualify = Qualify::Some;
    }
    state.operator.get_or_insert(operator);
    if state.target.is_none() {
        state.target = Some(target);
    }
}

fn has_pattern(case: Node) -> bool {
    labels(case).into_iter().any(|label| named_children(label).iter().any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern")))
}

/// Whether the switch is inside another switch, a statement or an expression: Error Prone leaves those alone.
fn inside_switch(node: Node) -> bool {
    let mut above = parent(node);
    while let Some(outer) = above {
        if outer.kind() == "switch_expression" {
            return true;
        }
        above = parent(outer);
    }
    false
}

pub fn refactor_switch(context: &Context, node: Node) {
    if node.kind() != "switch_expression" || !is_statement_switch(node) || context.resolver.index.source_level < FIRST_LEVEL || inside_switch(node) {
        return;
    }
    let all = cases(node);
    if all.iter().any(|case| !is_rule(*case)) {
        return;
    }
    let mut returned = Qualify::Nothing;
    let mut assigned = Assigned { qualify: Qualify::Nothing, target: None, operator: None, unsure: false };
    for case in &all {
        let statements = statements_of(*case);
        returned = return_case(returned, &statements);
        assignment_case(context, &mut assigned, &statements);
    }
    let (returns, assigns) = (returned == Qualify::All, assigned.qualify == Qualify::All);
    if !(returns || assigns) || continues_out_of(context, node) {
        return;
    }
    let covers = || {
        let Some(selector) = node.child_by_field_name("condition").and_then(|condition| condition.named_child(0)) else { return Answer::Maybe };
        match default_removable(context, selector, &label_names(context, &all)) {
            Removable::Yes => Answer::Yes,
            Removable::No => Answer::No,
            Removable::Unknown => Answer::Maybe,
        }
    };
    // The assignment switch must be exhaustive, which a default, a pattern or an enum covered in full makes it.
    let assignment = match (assigns, all.iter().any(|case| is_default(context, *case) || has_pattern(*case))) {
        (false, _) => Answer::No,
        (true, true) => Answer::Yes,
        (true, false) => covers(),
    };
    let assignment = if assignment == Answer::Yes && assigned.unsure { Answer::Maybe } else { assignment };
    // A return switch needs a switch that cannot complete normally, or an enum covered in full whose cases cannot.
    let returning = if !returns || !can_complete_normally(context, node) {
        Answer::of(returns)
    } else if all.iter().any(|case| rule_body(*case).is_none_or(|body| can_complete_normally(context, body))) {
        Answer::No
    } else {
        covers()
    };
    if assignment != Answer::No || returning != Answer::No {
        context.hand_back(CHECK, node);
    }
}
