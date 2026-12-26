//! Operators, assignments and casts.
use super::super::{Builder, Marks, find, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::pmd::tree::{ROOT, Value};
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn binary(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "InfixExpression", node);
        let operator = node.field("operator").map_or_default(|sign| self.text(sign));
        self.set(id, "Operator", text(operator));
        self.exprs_in(id, node, &["left", "right"]);
        id
    }

    pub fn instance_of(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "InfixExpression", node);
        self.set(id, "Operator", text("instanceof"));
        self.exprs_in(id, node, &["left"]);
        let (written, name, pattern) = (node.field("right"), node.field("name"), node.field("pattern"));
        match (written, name, pattern) {
            (Some(written), Some(name), _) => self.named_type_test(id, written, (name, find(node, "final"))),
            (_, _, Some(pattern)) => {
                let wrapper = self.at(id, "PatternExpression", pattern);
                self.set_no_constant(wrapper);
                self.pattern(wrapper, pattern);
            }
            (Some(written), None, None) => self.type_expression(id, written),
            _ => {}
        }
        id
    }

    /// The type and the variable after `instanceof`, which the grammar keeps as parts of the test itself.
    fn named_type_test(&mut self, parent: u32, written: Node<'t>, (name, last): (Node<'t>, Option<Node<'t>>)) {
        let (start, end) = (last.unwrap_or(written).start_byte(), name.end_byte());
        let wrapper = self.open(parent, "PatternExpression", None, start, end);
        self.set_no_constant(wrapper);
        let typed = self.open(wrapper, "TypePattern", None, start, end);
        self.set(typed, "Visibility", text("package"));
        let is_final = start != written.start_byte();
        let modifiers = self.modifier_list(typed, start, if is_final { &["final"] } else { &[] });
        self.node(modifiers).end = written.start_byte().min(start + "final".len());
        self.ty(typed, written);
        self.variable(typed, name, None, Marks::local("local", is_final));
    }

    pub fn unary(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "UnaryExpression", node);
        let sign = children(node).into_iter().find(|part| !part.is_named());
        let operand = code_children(node).first().copied();
        let is_prefix = operand.is_none_or(|operand| operand.start_byte() > node.start_byte());
        self.set(id, "Operator", text(sign.map_or_default(|sign| self.text(sign))));
        self.set(id, "prefix", flag(is_prefix));
        if let Some(operand) = operand {
            self.expr(id, operand);
        }
        id
    }

    pub fn assignment(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "AssignmentExpression", node);
        let operator = node.field("operator").map_or_default(|sign| self.text(sign));
        self.set(id, "Operator", text(operator));
        self.set(id, "Compound", flag(operator != "="));
        if let Some(target) = node.field("left") {
            let target = self.expr(id, target);
            self.masked_parentheses(target);
        }
        self.exprs_in(id, node, &["right"]);
        id
    }

    /// The parentheses around an assignment target, which the parsed text has as spaces (see `grammar::masked`).
    fn masked_parentheses(&mut self, id: u32) {
        let raw = self.file.text.as_bytes();
        let before = self.node(id).start;
        let (mut start, mut end, mut depth) = (before, self.node(id).end, 0);
        loop {
            let open = raw[..start].iter().rposition(|byte| !byte.is_ascii_whitespace());
            let close = (end..raw.len()).find(|at| !raw[*at].is_ascii_whitespace());
            match (open, close) {
                (Some(open), Some(close)) if raw[open] == b'(' && raw[close] == b')' => {
                    (start, end, depth) = (open, close + 1, depth + 1);
                }
                _ => break,
            }
        }
        if depth == 0 {
            return;
        }
        let known = match self.get(id, "ParenthesisDepth") {
            Some(Value::Whole(known)) => *known,
            _ => 0,
        };
        self.set(id, "Parenthesized", flag(true));
        self.set(id, "ParenthesisDepth", Value::Whole(known + depth));
        (self.node(id).start, self.node(id).end) = (start, end);
        let mut around = self.node(id).parent;
        while around != ROOT && self.node(around).start == before {
            self.node(around).start = start;
            around = self.node(around).parent;
        }
    }

    pub fn cast(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "CastExpression", node);
        let value = node.field("value");
        let mut types = code_children(node);
        types.retain(|kid| Some(*kid) != value);
        self.types_together(id, "IntersectionType", &types);
        self.exprs_in(id, node, &["value"]);
        id
    }
}
