//! Binary expressions, with the adjacent string literals of a `+` chain folded into one.
use super::{Printer, operator, quoted};
use crate::engine::source::parent;
use crate::java::types::expr::literal_text;
use tree_sitter::Node;

/// The binary expression that a `+` chain belongs to when javac's parser reads it in one go.
fn folds(node: Node) -> bool {
    let Some(up) = parent(node) else { return true };
    match up.kind() {
        "binary_expression" => false,
        "instanceof_expression" => up.child_by_field_name("left") != Some(node),
        _ => true,
    }
}

fn is_sum(node: Node) -> bool {
    node.kind() == "binary_expression" && operator(node).is_some_and(|op| op.kind() == "+")
}

fn is_string(node: &Node) -> bool {
    node.kind() == "string_literal"
}

/// The operands of a `+` chain from left to right.
fn operands(sum: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut at = Some(sum);
    while let Some(sum) = at.filter(|at| is_sum(*at)) {
        found.extend(sum.child_by_field_name("right"));
        at = sum.child_by_field_name("left");
    }
    found.extend(at);
    found.reverse();
    found
}

impl Printer<'_> {
    pub fn string(&self, text: &str, out: &mut String) {
        out.push('"');
        out.push_str(&quoted(text));
        out.push('"');
    }

    pub fn binary(&self, node: Node, out: &mut String) {
        if is_sum(node) && folds(node) {
            let operands = operands(node);
            if operands.windows(2).any(|pair| pair.iter().all(is_string)) {
                return self.folded(&operands, out);
            }
        }
        self.around_operator(node, out);
    }

    fn folded(&self, operands: &[Node], out: &mut String) {
        for (at, run) in operands
            .chunk_by(|left, right| is_string(left) && is_string(right))
            .enumerate()
        {
            if at > 0 {
                out.push_str(" + ");
            }
            if is_string(&run[0]) {
                let texts = run
                    .iter()
                    .map(|part| literal_text(self.file, *part).unwrap_or_default());
                self.string(&texts.collect::<String>(), out);
            } else {
                self.expression(run[0], out);
            }
        }
    }

    /// The left side, the operator between spaces and the right side, of an assignment too.
    pub fn around_operator(&self, node: Node, out: &mut String) {
        let (Some(left), Some(op), Some(right)) = (
            node.child_by_field_name("left"),
            operator(node),
            node.child_by_field_name("right"),
        ) else {
            return self.fallback(node, out);
        };
        self.expression(left, out);
        out.push(' ');
        out.push_str(op.kind());
        out.push(' ');
        self.expression(right, out);
    }
}
