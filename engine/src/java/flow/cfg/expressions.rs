use super::{Builder, Exit, Guard, TYPE_PARTS};
use crate::engine::source::named_children;
use tree_sitter::Node;

impl<'t> Builder<'t, '_> {
    pub(super) fn expression(&mut self, node: Node<'t>) {
        let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
        match node.kind() {
            "binary_expression" if matches!(operator, Some("&&" | "||")) => self.joined(node),
            "unary_expression" if operator == Some("!") => self.joined(node),
            "ternary_expression" => {
                let arms = ["consequence", "alternative"].map(|field| node.child_by_field_name(field));
                self.arms(Self::field(node, "condition"), arms, Self::expression);
                self.step(node);
            }
            "method_reference" => {
                let object = named_children(node).into_iter().next();
                self.operand(object.filter(|object| !TYPE_PARTS.contains(&object.kind())));
                self.step(node);
            }
            "switch_expression" => self.switch(node, false),
            "assignment_expression" => {
                self.assigned(Self::field(node, "left"), operator != Some("="));
                self.operand(node.child_by_field_name("right"));
                self.step(node);
            }
            "method_invocation" => self.call(node),
            "field_access" => {
                self.operand(node.child_by_field_name("object"));
                self.step(node);
            }
            "object_creation_expression" => self.creation(node),
            "instanceof_expression" => {
                self.operand(node.child_by_field_name("left"));
                self.step(node);
            }
            "cast_expression" => {
                self.operand(node.child_by_field_name("value"));
                self.step(node);
            }
            "lambda_expression" | "identifier" | "this" | "super" | "class_literal" | "true" | "false" => {
                self.step(node);
            }
            kind if kind.ends_with("_literal") => self.step(node),
            _ => {
                self.parts(node);
                self.step(node);
            }
        }
    }

    fn operand(&mut self, operand: Option<Node<'t>>) {
        if let Some(operand) = operand {
            self.expression(operand);
        }
    }

    fn assigned(&mut self, left: Node<'t>, compound: bool) {
        match left.kind() {
            "identifier" | "field_access" if compound => self.expression(left),
            "field_access" => self.operand(left.child_by_field_name("object")),
            "array_access" => {
                self.parts(left);
                self.step(left);
            }
            _ => {}
        }
    }

    fn creation(&mut self, node: Node<'t>) {
        for part in named_children(node) {
            if part.kind() == "argument_list" {
                self.parts(part);
            } else if !TYPE_PARTS.contains(&part.kind()) && node.child_by_field_name("type") != Some(part) {
                self.expression(part);
            }
        }
        self.step(node);
    }

    fn call(&mut self, node: Node<'t>) {
        self.operand(node.child_by_field_name("object"));
        let arguments = node.child_by_field_name("arguments");
        if let Some(arguments) = arguments {
            self.parts(arguments);
        }
        self.step(node);
        let mut written = arguments.map_or_default(named_children);
        written.retain(|part| !part.kind().ends_with("comment"));
        for guard in (self.setup.guards)(node) {
            self.guard(guard, &written);
        }
    }

    fn guard(&mut self, guard: Guard, written: &[Node<'t>]) {
        let (at, throws_when) = match guard {
            Guard::Always => {
                self.leave(Exit::End);
                return self.dead();
            }
            Guard::Unless(at) => (at, false),
            Guard::When(at) => (at, true),
        };
        let Some(tested) = written.get(at) else { return };
        let (after, throws) = (self.block(), self.block());
        if throws_when {
            self.test(*tested, throws, after);
        } else {
            self.test(*tested, after, throws);
        }
        self.current = after;
    }
}
