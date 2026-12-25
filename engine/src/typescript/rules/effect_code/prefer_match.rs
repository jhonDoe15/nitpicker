//! `effect-prefer-match`: a ternary whose test compares a value with a literal (`===`) and whose alternate is a
//! ternary comparing the same value text, reported once at the head of the chain.
use super::effect_program;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "effect-prefer-match";

fn message(subject: &str) -> String {
    format!(
        "This chain of ternaries compares `{subject}` with one literal after another. Write it with `Match.value({subject}).pipe(Match.when(\"a\", ...), Match.when(\"b\", ...), Match.orElse(...))`, or `Match.exhaustive` when every value is listed, so each case reads on its own line."
    )
}

/// `Literal` with a value that is neither `null` nor an object (a regular expression).
fn is_literal(node: Node) -> bool {
    node.is("Literal") && node.text("raw").as_deref() != Some("null") && !node.has("regex")
}

fn subject_of<'t>(text: &'t str, test: Node) -> Option<&'t str> {
    if !test.is("BinaryExpression") || test.text("operator").as_deref() != Some("===") {
        return None;
    }
    let (left, right) = test.node("left").zip(test.node("right"))?;
    let text_of = |node: Node| &text[node.start() as usize..node.end() as usize];
    if is_literal(right) {
        return Some(text_of(left));
    }
    is_literal(left).then(|| text_of(right))
}

fn chained_subject<'t>(text: &'t str, node: Node) -> Option<&'t str> {
    let subject = subject_of(text, node.node("test")?)?;
    let next = node.node("alternate").filter(|next| next.is("ConditionalExpression"))?;
    let chained = next.node("test").and_then(|test| subject_of(text, test)) == Some(subject);
    chained.then_some(subject)
}

pub fn check(context: &mut Context) {
    let Some(program) = effect_program(context, RULE) else {
        return;
    };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in program.subtree().filter(|node| node.is("ConditionalExpression")) {
        let in_chain = node.parent().is_some_and(|parent| {
            parent.is("ConditionalExpression")
                && parent.node("alternate") == Some(node)
                && chained_subject(text, parent).is_some()
        });
        if in_chain {
            continue;
        }
        if let Some(subject) = chained_subject(text, node) {
            found.push((node.start(), node.end(), message(subject)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
