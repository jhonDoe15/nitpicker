use crate::context::state::facts::{Open, Step, Value};
use crate::context::state::rust::{Lower, base, children};
use tree_sitter::Node;

impl Lower<'_> {
    pub(super) fn write(&mut self, node: Node, field: String, value: Value, other_instance: bool, out: &mut Vec<Step>) {
        self.written.insert(field.clone());
        out.push(Step::Write {
            field,
            line: self.file.line(node),
            value,
            other_instance,
        });
    }

    pub(super) fn receiver(&mut self, field: &str, object: Node) -> Option<bool> {
        if self.on_self(object) {
            return Some(false);
        }
        match self.type_of(object) {
            Some(kind) if kind == self.owner => Some(true),
            Some(kind) if self.types.contains_key(&kind) => None,
            _ => {
                self.opened.insert(field.to_string(), Open::UnknownReceiver);
                None
            }
        }
    }

    pub(super) fn elsewhere(&self, object: Node) -> bool {
        let known = |kind: String| kind != self.owner && self.types.contains_key(&kind);
        !self.on_self(object) && self.type_of(object).is_some_and(known)
    }

    pub(super) fn assign(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        let right = node.child_by_field_name("right");
        let plain = node.kind() == "assignment_expression";
        let field = self.field_of(left);
        if field.is_none() {
            self.within(node, left, out);
            self.expression(left, out);
        }
        if left.kind() == "identifier" && self.local(self.text(left)).is_some() {
            out.push(Step::Forget(self.text(left).to_string()));
        }
        if field.is_some() {
            self.accounted.insert(left.id());
        }
        if let Some((field, _)) = field.as_ref().filter(|_| !plain) {
            out.push(Step::Read(field.clone()));
        }
        right.into_iter().for_each(|right| self.expression(right, out));
        let value = right.filter(|_| plain).map_or(Value::Opaque, |right| self.value(right));
        let replaced = left.kind() == "unary_expression"
            && left
                .named_child(0)
                .and_then(|it| self.type_of(it))
                .is_some_and(|kind| kind == self.owner);
        if replaced {
            if right.is_none_or(|right| right.kind() != "struct_expression") {
                for field in self.fields.clone() {
                    self.write(node, field, Value::Opaque, false, out);
                }
            }
        } else if let Some((field, object)) = field {
            if let Some(other) = self.receiver(&field, object) {
                self.write(node, field, value, other, out);
            }
        }
    }

    pub(super) fn within(&mut self, node: Node, target: Node, out: &mut Vec<Step>) {
        let mut current = target;
        loop {
            let holder = match current.kind() {
                "field_expression" => current.child_by_field_name("value"),
                "index_expression" | "parenthesized_expression" | "unary_expression" => current.named_child(0),
                _ => None,
            };
            let Some(holder) = holder else { return };
            current = holder;
            if let Some((field, object)) = self.field_of(current) {
                self.accounted.insert(current.id());
                if let Some(other) = self.receiver(&field, object) {
                    self.write(node, field, Value::Changed { by: "=".to_string() }, other, out);
                }
                return;
            }
        }
    }

    pub(super) fn moved(&mut self, arguments: Option<Node>) {
        let whole = arguments.map(children).unwrap_or_default().into_iter().any(|argument| {
            let text = self.text(argument).trim_start_matches("&mut ").trim_start_matches('*');
            let held = self
                .local(text)
                .cloned()
                .flatten()
                .is_some_and(|kind| base(&kind) == self.owner);
            held || (text == "self" && self.implementing())
        });
        if whole {
            for field in self.fields.clone() {
                self.opened.insert(field, Open::Unrecognised);
            }
        }
    }
}
