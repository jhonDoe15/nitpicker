//! simplify-set-operations: with `v`, a class whose set operations De Morgan's laws or a complement write simpler,
//! reported when the rewritten class holds the same set.
use crate::typescript::rules::regexp::analysis::chars::element;
use crate::typescript::rules::regexp::ast::{self, Id, Kind};
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/simplify-set-operations";

fn is_negate(run: &Run, id: Id) -> bool {
    let node = run.pattern.node(id);
    let negatable = match node.kind {
        Kind::CharacterClass | Kind::ExpressionCharacterClass => true,
        Kind::CharacterSet(_) => !node.strings,
        _ => false,
    };
    negatable && node.negate
}

/// `getRawTextToNot`: the text of the element without its negation.
fn not(run: &mut Run, id: Id) -> String {
    let raw = run.raw(id);
    let mut characters = raw.chars();
    let first = characters.next().map(String::from).unwrap_or_default();
    let second = characters.next();
    let rest: String = characters.collect();
    match run.pattern.node(id).kind {
        Kind::CharacterClass | Kind::ExpressionCharacterClass => first + &rest,
        _ => {
            first
                + &second
                    .map(|second| second.to_lowercase().to_string())
                    .unwrap_or_default()
                + &rest
        }
    }
}

/// `collectIntersectionOperands`.
fn operands(run: &Run, expression: Id) -> Vec<Id> {
    let mut found = Vec::new();
    let mut operand = expression;
    while run.pattern.node(operand).kind == Kind::ClassIntersection {
        found.push(run.pattern.children(operand)[1]);
        operand = run.pattern.children(operand)[0];
    }
    found.push(operand);
    found.reverse();
    found
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) || !run.flags.unicode_sets {
        return;
    }
    for id in 0..run.pattern.nodes.len() {
        match run.pattern.node(id).kind {
            Kind::CharacterClass => {
                conjunction(run, id);
            }
            Kind::ExpressionCharacterClass => {
                if !disjunction(run, id) && !subtraction(run, id) {
                    expressions(run, id);
                }
            }
            _ => {}
        }
    }
}

/// `reportWhenFixedIsCompatible`: reports when the fixed text is one class element with the same set.
fn compatible(run: &mut Run, report: Id, target: Id, message: &str, fixed: String) -> bool {
    let set = run.analysis.set(target);
    let Some(parsed) = ast::parse(&fixed, false, true) else {
        return false;
    };
    let [alternative] = parsed.children(0) else {
        return false;
    };
    let [only] = parsed.children(*alternative) else {
        return false;
    };
    let kind = parsed.node(*only).kind;
    if matches!(
        kind,
        Kind::Assertion(_) | Kind::Quantifier | Kind::CapturingGroup | Kind::Group | Kind::Backreference
    ) {
        return false;
    }
    let Some(converted) = element::unicode_set(&parsed, *only, run.flags) else {
        run.refused = true;
        return false;
    };
    if *set != converted {
        return false;
    }
    run.report_node(RULE, report, message.to_string());
    true
}

/// `toNegationOfConjunction`: `[[^a][^b]]` is `[^a&&b]`.
fn conjunction(run: &mut Run, class: Id) -> bool {
    let elements = run.pattern.children(class).to_vec();
    if elements.len() <= 1 || !elements.iter().all(|element| is_negate(run, *element)) {
        return false;
    }
    let fixed: Vec<String> = elements.iter().map(|element| not(run, *element)).collect();
    let caret = if run.pattern.node(class).negate { "" } else { "^" };
    let message = "This character class can be converted to the negation of a conjunction using De Morgan's laws.";
    compatible(run, class, class, message, format!("[{caret}{}]", fixed.join("&&")))
}

/// `toNegationOfDisjunction`: `[[^a]&&[^b]]` is `[^ab]`.
fn disjunction(run: &mut Run, class: Id) -> bool {
    let expression = run.pattern.children(class)[0];
    if run.pattern.node(expression).kind != Kind::ClassIntersection {
        return false;
    }
    let all = operands(run, expression);
    let (negated, others): (Vec<Id>, Vec<Id>) = all.iter().partition(|operand| is_negate(run, **operand));
    let fixed: String = negated.iter().map(|operand| not(run, *operand)).collect();
    let negate = run.pattern.node(class).negate;
    let message = |target: &str| {
        format!("This {target} can be converted to the negation of a disjunction using De Morgan's laws.")
    };
    if negated.len() == all.len() {
        let caret = if negate { "" } else { "^" };
        return compatible(
            run,
            class,
            class,
            &message("character class"),
            format!("[{caret}{fixed}]"),
        );
    }
    if negated.len() < 2 {
        return false;
    }
    let Some(report) = negated.last().and_then(|last| run.pattern.parent(*last)) else {
        return false;
    };
    let mut tests = vec![format!("[^{fixed}]")];
    tests.extend(others.iter().map(|other| run.raw(*other)));
    let caret = if negate { "^" } else { "" };
    compatible(
        run,
        report,
        class,
        &message("expression"),
        format!("[{caret}{}]", tests.join("&&")),
    )
}

/// `toSubtraction`: `[a&&[^b]]` is `[a--b]`.
fn subtraction(run: &mut Run, class: Id) -> bool {
    let expression = run.pattern.children(class)[0];
    if run.pattern.node(expression).kind != Kind::ClassIntersection {
        return false;
    }
    let all = operands(run, expression);
    let Some(&negated) = all.iter().find(|operand| is_negate(run, **operand)) else {
        return false;
    };
    let others: Vec<String> = all
        .iter()
        .filter(|operand| **operand != negated)
        .map(|operand| run.raw(*operand))
        .collect();
    let mut left = others.join("&&");
    if others.len() >= 2 {
        left = format!("[{left}]");
    }
    let right = not(run, negated);
    let caret = if run.pattern.node(class).negate { "^" } else { "" };
    compatible(
        run,
        expression,
        class,
        "This expression can be converted to the subtraction.",
        format!("[{caret}{left}--{right}]"),
    )
}

/// The intersections a subtraction of a complement gives, `toIntersection` for each operation of the class.
fn expressions(run: &mut Run, class: Id) {
    let mut operand = run.pattern.children(class)[0];
    let mut right: Option<Id> = None;
    while matches!(
        run.pattern.node(operand).kind,
        Kind::ClassIntersection | Kind::ClassSubtraction
    ) {
        intersection(run, operand, right, class);
        right = Some(run.pattern.children(operand)[1]);
        operand = run.pattern.children(operand)[0];
    }
}

/// `toIntersection`: `[a--[^b]]` is `[a&&b]`.
fn intersection(run: &mut Run, expression: Id, outer_right: Option<Id>, class: Id) -> bool {
    if run.pattern.node(expression).kind != Kind::ClassSubtraction {
        return false;
    }
    let (left, right) = (run.pattern.children(expression)[0], run.pattern.children(expression)[1]);
    if !is_negate(run, right) {
        return false;
    }
    let mut left_text = run.raw(left);
    if run.pattern.node(left).kind == Kind::ClassSubtraction {
        left_text = format!("[{left_text}]");
    }
    let mut fixed = format!("{left_text}&&{}", not(run, right));
    if outer_right.is_some() {
        fixed = format!("[{fixed}]");
    }
    let (outer, inner) = (run.pattern.node(class).clone(), run.pattern.node(expression).clone());
    let before = run.text(outer.start, inner.start);
    let after = run.text(inner.end, outer.end);
    compatible(
        run,
        expression,
        class,
        "This expression can be converted to the intersection.",
        format!("{before}{fixed}{after}"),
    )
}
