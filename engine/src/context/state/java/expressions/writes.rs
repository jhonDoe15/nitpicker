use super::simple;
use crate::context::state::facts::{Open, Step, Value};
use crate::context::state::java::Lower;
use crate::context::state::java::values::capital;
use tree_sitter::Node;

impl Lower<'_> {
    pub(super) fn type_of(&self, object: Node) -> Option<String> {
        match object.kind() {
            "identifier" => self.local(self.text(object)).cloned().flatten(),
            "cast_expression" => object.child_by_field_name("type").map(|it| self.text(it).to_string()),
            "parenthesized_expression" => object.named_child(0).and_then(|inner| self.type_of(inner)),
            _ => None,
        }
    }

    pub(super) fn within(&mut self, node: Node, target: Node, out: &mut Vec<Step>) {
        let mut current = target;
        loop {
            let holder = match current.kind() {
                "field_access" => current.child_by_field_name("object"),
                "array_access" => current.child_by_field_name("array"),
                "parenthesized_expression" => current.named_child(0),
                "cast_expression" => current.child_by_field_name("value"),
                _ => None,
            };
            let Some(holder) = holder else { return };
            current = holder;
            if let Some((field, object)) = self.field_of(current) {
                self.accounted.insert(current.id());
                if let Some(other_instance) = self.receiver(&field, current, object) {
                    let value = Value::Changed { by: "=".to_string() };
                    self.written.insert(field.clone());
                    out.push(Step::Write {
                        field,
                        line: self.file.line(node),
                        value,
                        other_instance,
                    });
                }
                return;
            }
        }
    }

    pub(super) fn mutate(&mut self, node: Node, object: Option<Node>, name: &str, out: &mut Vec<Step>) {
        let Some(target) = object else { return };
        let Some((field, object)) = self.field_of(target) else {
            return;
        };
        self.accounted.insert(target.id());
        let Some(other_instance) = self.receiver(&field, target, object) else {
            return;
        };
        let value = Value::Changed { by: name.to_string() };
        self.written.insert(field.clone());
        out.push(Step::Write {
            field,
            line: self.file.line(node),
            value,
            other_instance,
        });
    }

    pub(super) fn receiver(&mut self, field: &str, target: Node, object: Option<Node>) -> Option<bool> {
        if let Some(mine) = self.known(target) {
            let elsewhere = |object: Node| !matches!(object.kind(), "this" | "super") && !self.own_object(Some(object));
            return mine.then(|| object.is_some_and(elsewhere));
        }
        if self.own_object(object) {
            return Some(false);
        }
        let object = object?;
        let text = self.text(object);
        let type_name = object.kind() == "identifier" && capital(text) && self.local(text).is_none();
        if object.kind() == "this" || type_name {
            return None;
        }
        match self.type_of(object).as_deref().map(simple) {
            Some(kind) if kind == self.owner => Some(true),
            Some("var") | None => {
                self.opened.insert(field.to_string(), Open::UnknownReceiver);
                None
            }
            Some(_) => None,
        }
    }

    pub(super) fn assign(&mut self, node: Node, target: Node, value: Option<Node>, out: &mut Vec<Step>) {
        if target.kind() == "identifier" && self.local(self.text(target)).is_some() {
            self.accounted.insert(target.id());
            out.push(Step::Forget(self.text(target).to_string()));
        }
        let Some((field, object)) = self.field_of(target) else {
            self.within(node, target, out);
            self.expression(target, out);
            if let Some(value) = value {
                self.expression(value, out);
            }
            return;
        };
        let plain = value.is_some()
            && node
                .child_by_field_name("operator")
                .is_none_or(|it| self.text(it) == "=");
        if !plain {
            out.push(Step::Read(field.clone()));
        }
        if let Some(value) = value {
            self.expression(value, out);
        }
        let Some(other_instance) = self.receiver(&field, target, object) else {
            self.accounted.insert(target.id());
            return;
        };
        self.accounted.insert(target.id());
        let value = value.filter(|_| plain).map_or(Value::Opaque, |value| self.value(value));
        self.written.insert(field.clone());
        out.push(Step::Write {
            field,
            line: self.file.line(node),
            value,
            other_instance,
        });
    }
}
