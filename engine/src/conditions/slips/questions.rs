//! What must hold for an operation on whole numbers to be right, and what to say when it does not.
use super::candidates::{Candidate, Kind};
use crate::conditions::facts::terms::{TermScope, term_of};
use crate::conditions::node::{Node, Tree, Width};
use crate::typescript::rules::logic_terms::{Term, ValueModel, logical, not, same_answer};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const LARGEST_GO_SIZE: i128 = 1 << 48;
const GO_SIZE: Width = Width { bits: 64, signed: true };

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern of a value the solver names")
}

static NAMED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?-u:\b)(?:name|member|index|call|this):"(?:bound:)?([^"]*)""#));
static MEMBER_READ: LazyLock<Regex> = LazyLock::new(|| pattern(r"\(([A-Za-z0-9_$]+) ([A-Za-z0-9_$.]+)\)"));
static GO_SIZE_CALL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\(call free:(len|cap) ([^()\s\u{feff}]+)\)"));

pub struct Question {
    pub holds: Term,
    /// The message for the values that break it.
    pub subject: Box<dyn Fn(&str) -> String>,
    pub fix: &'static str,
}

fn number_like(value: i128, width: Width) -> Term {
    let mut term = Term::new("literal", Some(&value.to_string()), Vec::new());
    term.bits = Some(width.bits);
    term.signed = width.signed;
    term
}

fn compared(operator: &str, left: Term, right: Term) -> Term {
    Term::new("binary", Some(operator), vec![left, right])
}

fn with_members_read(mut found: String) -> String {
    loop {
        let read = MEMBER_READ.replace_all(&found, |read: &Captures| match &read[1] {
            "call" => read[0].to_string(),
            field => format!("{}.{field}", &read[2]),
        });
        if read == found {
            return found;
        }
        found = read.into_owned();
    }
}

fn shown_inputs(found: &str) -> String {
    let named = NAMED.replace_all(found, "$1").into_owned();
    let read = with_members_read(named);
    let shown = GO_SIZE_CALL.replace_all(&read, "$1($2)");
    if shown.is_empty() {
        "some inputs".to_string()
    } else {
        shown.into_owned()
    }
}

fn is_constant(term: &Term) -> bool {
    match &term.children[..] {
        [] => term.kind == "literal",
        children => children.iter().all(is_constant),
    }
}

fn text_of(node: &Node) -> String {
    node.text
        .as_deref()
        .map_or_else(|| format!("the expression on line {}", node.line()), str::to_string)
}

/// The two sides of the difference, and how to say that it overflows.
fn overflow(difference: &Tree, scope: &TermScope) -> Option<(Term, Term, impl Fn(&str) -> String + 'static)> {
    let left = term_of(difference.child(0), scope)?;
    let right = term_of(difference.child(1), scope)?;
    let always = is_constant(&left) && is_constant(&right);
    let phrase = move |found: &str| match always {
        true => "the subtraction overflows".to_string(),
        false => format!("the subtraction overflows for {}", shown_inputs(found)),
    };
    Some((left, right, phrase))
}

fn difference_question(
    node: &Tree,
    difference: &Tree,
    operator: &str,
    go: bool,
    scope: &TermScope,
) -> Option<Question> {
    let (left, right, phrase) = overflow(difference, scope)?;
    let tested = term_of(node, scope).expect("condition slips: a test of two terms is one");
    let text = text_of(node);
    Some(Question {
        holds: same_answer(tested, compared(operator, left, right)),
        subject: Box::new(move |found| format!("`{text}` does not compare the operands: {}", phrase(found))),
        fix: match go {
            true => "Compare the operands directly, or use `cmp.Compare`.",
            false => "Compare the operands directly, or use `Integer.compare`/`Long.compare`.",
        },
    })
}

fn comparer_question(difference: &Tree, width: Width, go: bool, scope: &TermScope) -> Option<Question> {
    let (left, right, phrase) = overflow(difference, scope)?;
    let result = term_of(difference, scope).expect("condition slips: a difference of two terms is one");
    let agrees = |operator: &str| {
        same_answer(
            compared(operator, result.clone(), number_like(0, width)),
            compared(operator, left.clone(), right.clone()),
        )
    };
    let text = text_of(difference);
    Some(Question {
        holds: logical(Some("&&"), vec![agrees(">"), agrees("<")]),
        subject: Box::new(move |found| format!("`{text}` is not a valid comparison result: {}", phrase(found))),
        fix: match go {
            true => "Return `cmp.Compare(a, b)` instead of the difference.",
            false => "Return `Integer.compare(a, b)` (or `Long.compare`) instead of the difference.",
        },
    })
}

fn remainder_question(node: &Tree, dividend: &Tree, go: bool, scope: &TermScope) -> Option<Question> {
    let divided = term_of(dividend, scope)?;
    let text = text_of(node);
    Some(Question {
        holds: compared(">=", divided, number_like(0, dividend.width?)),
        subject: Box::new(move |found| {
            let inputs = shown_inputs(found);
            format!("`{text}` never matches a negative value, whose remainder is negative: {inputs}")
        }),
        fix: match go {
            true => "Compare the remainder with 0 (`!= 0`).",
            false => "Compare the remainder with 0 (`!= 0`), or use `Math.floorMod`.",
        },
    })
}

fn absolute_question(node: &Tree, argument: &Tree, used_as: &'static str, scope: &TermScope) -> Option<Question> {
    let value = term_of(argument, scope)?;
    let width = argument.width?;
    let least = width.least();
    let text = text_of(node);
    Some(Question {
        holds: not(compared("===", value, number_like(least, width))),
        subject: Box::new(move |_| {
            format!("`{text}` uses `Math.abs` as {used_as}, but the absolute value of {least} is still negative")
        }),
        fix: "Use `Math.floorMod(x, n)`, or mask the hash with `& Integer.MAX_VALUE`.",
    })
}

pub fn question(candidate: &Candidate, go: bool, scope: &TermScope) -> Option<Question> {
    let node = &candidate.node;
    match &candidate.kind {
        Kind::Difference { difference, operator } => difference_question(node, difference, operator, go, scope),
        Kind::Comparer { difference } => comparer_question(difference, difference.width?, go, scope),
        Kind::Remainder { dividend } => remainder_question(node, dividend, go, scope),
        Kind::Absolute { argument, used_as } => absolute_question(node, argument, used_as, scope),
    }
}

/// That no size in the term is larger than memory allows.
pub fn size_bounds(term: &Term, bounds: &mut Vec<Term>) {
    for child in &term.children {
        size_bounds(child, bounds);
    }
    if term.model == Some(ValueModel::Size) && term.bits.is_some() {
        bounds.push(compared("<=", term.clone(), number_like(LARGEST_GO_SIZE, GO_SIZE)));
    }
}
