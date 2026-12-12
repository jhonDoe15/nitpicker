//! `shared/logic/shorter/render.mts` in the C style: a skeleton printed with `&&`, `||` and `!`, adding only the
//! parentheses its structure needs.
use super::skeleton::{Leaf, Op, Skeleton};
use crate::typescript::rules::logic_terms::Term;

const SIMPLE: [&str; 6] = ["name", "literal", "this", "member", "index", "call"];
const LOOSE: [&str; 4] = ["conditional", "opaque", "assign", "lambda"];

enum Shape {
    Leaf,
    Not,
    Chain(Op),
}

fn is_simple(term: &Term) -> bool {
    SIMPLE.contains(&term.kind) && !(term.kind == "name" && term.value().unwrap_or("undefined").starts_with('#'))
}

fn leaf_text(leaf: &Leaf, is_negated: bool, text_of: &dyn Fn(&Leaf) -> String) -> String {
    let text = text_of(leaf);
    if LOOSE.contains(&leaf.term.kind) || (is_negated && !is_simple(&leaf.term)) {
        format!("({text})")
    } else {
        text
    }
}

fn rendered(node: &Skeleton, text_of: &dyn Fn(&Leaf) -> String) -> (String, Shape) {
    match node {
        Skeleton::Leaf(leaf) => (leaf_text(leaf, false, text_of), Shape::Leaf),
        Skeleton::Not(kid) => {
            let inner = match kid.as_ref() {
                Skeleton::Leaf(leaf) => leaf_text(leaf, true, text_of),
                Skeleton::Not(_) => rendered(kid, text_of).0,
                Skeleton::Chain(..) => format!("({})", rendered(kid, text_of).0),
            };
            (format!("!{inner}"), Shape::Not)
        }
        Skeleton::Chain(op, kids) => {
            let texts: Vec<String> = kids
                .iter()
                .map(|kid| match rendered(kid, text_of) {
                    (text, Shape::Chain(Op::Or)) if *op == Op::And => format!("({text})"),
                    (text, _) => text,
                })
                .collect();
            (texts.join(&format!(" {} ", op.operator())), Shape::Chain(*op))
        }
    }
}

pub fn render(skeleton: &Skeleton, text_of: &dyn Fn(&Leaf) -> String) -> String {
    rendered(skeleton, text_of).0
}

pub fn render_texts(skeleton: &Skeleton) -> String {
    render(skeleton, &|leaf| leaf.text.clone())
}
