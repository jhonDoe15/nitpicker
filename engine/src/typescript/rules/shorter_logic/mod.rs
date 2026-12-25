//! `shorter-boolean-logic`: a condition with an exactly equivalent form that has fewer operands, reported with that
//! form and the reason for every dropped or merged operand, and fixed when the condition holds no comment or type
//! syntax.
mod candidates;
mod guards;
mod render;
mod search;
mod skeleton;

use self::guards::GuardOptions;
use self::render::render;
use self::search::find_shorter;
use self::skeleton::{Leaf, skeleton_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::decided::built::Built;
use crate::typescript::rules::decided::scan::{Scan, inside};
use crate::typescript::rules::logic_terms::{Term, key};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::strings::is_space;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

const RULE: &str = "shorter-boolean-logic";
const TYPE_SYNTAX: [&str; 5] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSInstantiationExpression",
];
const TEST_PARENTS: [&str; 5] = [
    "IfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ConditionalExpression",
];
const REFERENCES: [&str; 4] = ["name", "member", "index", "this"];

/// `text.replaceAll(/\s+/gu, ' ')`.
fn single_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    let mut in_space = false;
    for character in text.chars() {
        if is_space(character) {
            if !in_space {
                line.push(' ');
            }
            in_space = true;
        } else {
            line.push(character);
            in_space = false;
        }
    }
    line
}

fn is_connective(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    match node.kind() {
        "UnaryExpression" => node.text("operator").as_deref() == Some("!"),
        "LogicalExpression" => matches!(node.text("operator").as_deref(), Some("&&" | "||")),
        _ => false,
    }
}

fn top_of(node: Node) -> Node {
    let mut top = node;
    while is_connective(top.parent()) {
        top = top.parent().expect("a connective parent");
    }
    top
}

fn is_test(node: Node) -> bool {
    node.parent()
        .is_some_and(|parent| TEST_PARENTS.contains(&parent.kind()) && parent.node("test") == Some(node))
}

fn strip_negations(term: &Term) -> &Term {
    let mut current = term;
    while current.is_not() {
        current = &current.children[0];
    }
    current
}

fn bare_reference(term: &Term) -> Option<&Term> {
    Some(strip_negations(term)).filter(|stripped| REFERENCES.contains(&stripped.kind))
}

fn used_beyond_truthiness(node: &Term, wanted: &str) -> bool {
    let own = bare_reference(node).is_none() && node.children.iter().any(|child| key(child) == wanted);
    own || node.children.iter().any(|child| used_beyond_truthiness(child, wanted))
}

fn is_nullish(term: &Term) -> bool {
    term.is_literal("null") || (term.kind == "name" && term.value() == Some("undefined"))
}

/// `isNarrowingLeaf`: TypeScript narrows on this leaf, so dropping it could change a later operand's type.
fn is_narrowing_leaf(leaf: &Leaf, leaves: &[Rc<Leaf>]) -> bool {
    if let Some(reference) = bare_reference(&leaf.term) {
        let wanted = key(reference);
        return leaves
            .iter()
            .filter(|other| other.id != leaf.id)
            .any(|other| used_beyond_truthiness(&other.term, &wanted));
    }
    if !leaf.term.is_equality() {
        return false;
    }
    let sides = &leaf.term.children;
    let is_typeof = |side: &Term| side.kind == "unary" && side.value() == Some("typeof");
    (sides.iter().any(is_nullish) && sides.iter().any(|side| bare_reference(side).is_some()))
        || sides.iter().any(is_typeof)
}

fn is_boolean_typed(types: Option<&RefCell<Types>>, node: Node) -> bool {
    let Some(mut types) = types.map(RefCell::borrow_mut) else {
        return false;
    };
    let Some(kind) = types.type_at(node.start(), node.end()) else {
        types.refuse("the compiler has no type for a part of a condition");
        return false;
    };
    let parts = if kind.flags & type_flags::UNION != 0 {
        types.parts(&kind).to_vec()
    } else {
        vec![kind]
    };
    parts.iter().all(|part| part.flags & type_flags::BOOLEAN_LIKE != 0)
}

struct Report {
    range: (u32, u32),
    message: String,
    fix: Option<String>,
}

/// The term with the ranges of the syntax its parts came from.
fn ranged(built: &Built) -> Term {
    let mut term = built.head.clone();
    term.children = built.children.iter().map(ranged).collect();
    term.placed(built.range)
}

fn check_top(top: Node, scan: &Scan, types: Option<&RefCell<Types>>, comments: &[(u32, u32)]) -> Option<Report> {
    let source = scan.file.text;
    let term = ranged(&scan.condition_term(top));
    let text = |part: &Term| {
        let (start, end) = part.range.unwrap_or((0, 0));
        single_line(&source[start as usize..end as usize])
    };
    let skeleton = skeleton_of(&term, &text);
    let parts = inside(top);
    let is_boolean = |leaf: &Leaf| {
        let Some(range) = leaf.term.range else { return false };
        parts
            .iter()
            .filter(|node| node.kind() != "Literal" && (node.start(), node.end()) == range)
            .any(|node| is_boolean_typed(types, *node))
    };
    let options = GuardOptions {
        boolean_context: term.is_not() || is_test(top),
        is_pinned: &is_narrowing_leaf,
        is_boolean: &is_boolean,
    };
    let found = find_shorter(&skeleton, &options)?;
    let (start, end) = (top.start(), top.end());
    let holds_type_syntax = top.descendants().iter().any(|node| TYPE_SYNTAX.contains(&node.kind()));
    let holds_comment = comments.iter().any(|(from, to)| *from >= start && *to <= end);
    let fix = (!holds_type_syntax && !holds_comment).then(|| {
        render(&found.skeleton, &|leaf| {
            let (from, to) = leaf.term.range.unwrap_or((0, 0));
            source[from as usize..to as usize].to_string()
        })
    });
    let condition = single_line(&source[start as usize..end as usize]);
    let message = format!(
        "`{condition}` can be written as `{}`: {}.",
        found.form,
        found.reasons.join("; ")
    );
    Some(Report {
        range: (start, end),
        message,
        fix,
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let types = context.types;
    let refused = || types.is_some_and(|types| types.borrow().refused.is_some());
    if refused() {
        return;
    }
    let scan = Scan::new(view, scopes, context.semantic, context.file, types);
    let comments: Vec<(u32, u32)> = context
        .file
        .program
        .comments
        .iter()
        .map(|comment| (comment.span.start, comment.span.end))
        .collect();
    let mut seen = HashSet::new();
    let mut reports = Vec::new();
    for node in view.nodes() {
        if !(node.is("LogicalExpression") && is_connective(Some(node))) {
            continue;
        }
        let top = top_of(node);
        if !seen.insert(top.index) {
            continue;
        }
        reports.extend(check_top(top, &scan, types, &comments));
        if refused() {
            return;
        }
    }
    for Report {
        range: (start, end),
        message,
        fix,
    } in reports
    {
        match fix {
            Some(text) => context.report_fixing(
                RULE,
                (start, Some(end)),
                message,
                &Fixes::fix(vec![Edit::replace(start, end, text)]),
            ),
            None => context.report_range(RULE, start, Some(end), message),
        }
    }
}
