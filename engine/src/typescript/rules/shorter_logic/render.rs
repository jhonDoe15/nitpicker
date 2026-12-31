//! A skeleton printed with the operators of its language, adding only the parentheses its structure needs.
use super::skeleton::{Leaf, Op, Skeleton};
use crate::typescript::rules::logic_terms::Term;

const SIMPLE: [&str; 6] = ["name", "literal", "this", "member", "index", "call"];
const LOOSE: [&str; 4] = ["conditional", "opaque", "assign", "lambda"];

/// How a language writes its boolean operators.
#[derive(Clone, Copy)]
pub struct Style {
    and: &'static str,
    or: &'static str,
    not: &'static str,
}

pub const C_STYLE: Style = Style {
    and: "&&",
    or: "||",
    not: "!",
};
pub const PYTHON_STYLE: Style = Style {
    and: "and",
    or: "or",
    not: "not ",
};

impl Style {
    pub fn operator(self, op: Op) -> &'static str {
        match op {
            Op::And => self.and,
            Op::Or => self.or,
        }
    }
}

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

fn rendered(node: &Skeleton, style: Style, text_of: &dyn Fn(&Leaf) -> String) -> (String, Shape) {
    match node {
        Skeleton::Leaf(leaf) => (leaf_text(leaf, false, text_of), Shape::Leaf),
        Skeleton::Not(kid) => {
            let inner = match kid.as_ref() {
                Skeleton::Leaf(leaf) => leaf_text(leaf, true, text_of),
                Skeleton::Not(_) => rendered(kid, style, text_of).0,
                Skeleton::Chain(..) => format!("({})", rendered(kid, style, text_of).0),
            };
            (format!("{}{inner}", style.not), Shape::Not)
        }
        Skeleton::Chain(op, kids) => {
            let texts: Vec<String> = kids
                .iter()
                .map(|kid| match rendered(kid, style, text_of) {
                    (text, Shape::Chain(Op::Or)) if *op == Op::And => format!("({text})"),
                    (text, _) => text,
                })
                .collect();
            (texts.join(&format!(" {} ", style.operator(*op))), Shape::Chain(*op))
        }
    }
}

pub fn render(skeleton: &Skeleton, style: Style, text_of: &dyn Fn(&Leaf) -> String) -> String {
    rendered(skeleton, style, text_of).0
}

pub fn render_texts(skeleton: &Skeleton, style: Style) -> String {
    render(skeleton, style, &|leaf| leaf.text.clone())
}
