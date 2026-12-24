use super::{Reader, operator};
use crate::engine::source::parent;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Everywhere,
    Package,
    Nowhere,
}

#[derive(Clone)]
pub struct Home {
    pub method: String,
    pub negated: bool,
    pub reach: Reach,
}

impl Reader<'_> {
    pub(super) fn answering(&self, condition: Node, negated: bool) -> Option<Home> {
        let mut negated = negated;
        let mut held = parent(condition)?;
        while matches!(held.kind(), "parenthesized_expression" | "unary_expression") {
            if held.kind() == "unary_expression" {
                (operator(self.file, held) == Some("!")).then_some(())?;
                negated = !negated;
            }
            held = parent(held)?;
        }
        (held.kind() == "return_statement").then_some(())?;
        let body = parent(held).filter(|block| block.kind() == "block")?;
        let mut cursor = body.walk();
        let statements = body.named_children(&mut cursor).filter(|child| !child.is_extra()).count();
        let method = parent(body).filter(|held| held.kind() == "method_declaration" && statements == 1)?;
        let parameters = method.child_by_field_name("parameters")?;
        let name = method.child_by_field_name("name")?;
        let reach = self.reach(method);
        (parameters.named_child_count() == 0).then(|| Home {
            method: self.file.text_of(name).to_string(),
            negated,
            reach,
        })
    }

    fn reach(&self, method: Node) -> Reach {
        let mut cursor = method.walk();
        let modifiers = method.named_children(&mut cursor).find(|child| child.kind() == "modifiers");
        let written = modifiers.map(|held| self.file.text_of(held)).unwrap_or_default();
        let has = |word: &str| written.split_whitespace().any(|part| part == word);
        let in_interface = parent(method).is_some_and(|body| body.kind() == "interface_body");
        if has("private") {
            Reach::Nowhere
        } else if has("public") || in_interface {
            Reach::Everywhere
        } else {
            Reach::Package
        }
    }
}
