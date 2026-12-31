//! Conditions of the source joined or negated in the words of their language.
use crate::near::tree::{Node, Tree};

#[derive(Clone, Copy, PartialEq)]
pub enum Operator {
    And,
    Or,
}

fn is_python(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, extension)| extension == "py")
}

impl Operator {
    pub fn spelled(self, file: &str) -> &'static str {
        match (self, is_python(file)) {
            (Operator::And, true) => "and",
            (Operator::And, false) => "&&",
            (Operator::Or, true) => "or",
            (Operator::Or, false) => "||",
        }
    }

    fn of(node: &Node) -> Option<Operator> {
        match node.value.as_deref()? {
            "&&" | "and" => Some(Operator::And),
            "||" | "or" => Some(Operator::Or),
            _ => None,
        }
    }
}

fn is_negation(node: &Node) -> bool {
    node.is("unary") && matches!(node.value.as_deref(), Some("!" | "not"))
}

fn is_operand(node: &Node) -> bool {
    matches!(&*node.kind, "name" | "literal" | "this" | "member" | "index" | "call")
}

/// Whether the node needs no parentheses between two of the operators.
fn is_tight(node: &Node, operator: Operator) -> bool {
    if is_operand(node) || is_negation(node) {
        return true;
    }
    node.is("binary") && Operator::of(node).map_or(!node.value_is("??"), |own| own == operator || own == Operator::And)
}

fn source(node: &Node) -> &str {
    node.text.as_deref().unwrap_or_default()
}

pub fn joined(nodes: &[&Tree], operator: Operator, file: &str) -> String {
    let operands: Vec<String> = nodes
        .iter()
        .map(|node| {
            if is_tight(node, operator) {
                source(node).to_string()
            } else {
                format!("({})", source(node))
            }
        })
        .collect();
    operands.join(&format!(" {} ", operator.spelled(file)))
}

pub fn negated(node: &Node, file: &str) -> String {
    let negates = node.children.first().filter(|_| is_negation(node));
    if let Some(text) = negates.and_then(|operand| operand.text.as_deref()) {
        return text.to_string();
    }
    let not = if is_python(file) { "not " } else { "!" };
    if is_operand(node) {
        format!("{not}{}", source(node))
    } else {
        format!("{not}({})", source(node))
    }
}

pub fn if_head(text: &str, file: &str) -> String {
    match file.rsplit_once('.') {
        Some((_, "py")) => format!("if {text}:"),
        Some((_, "go")) => format!("if {text}"),
        _ => format!("if ({text})"),
    }
}
