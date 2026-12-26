//! Lowers what TypeScript code writes to a field.
use crate::context::state::facts::{Step, Value};
use crate::context::state::typescript::Lower;
use crate::typescript::rules::support::view::Node;

impl Lower<'_> {
    pub(super) fn write(&mut self, node: Node, field: String, value: Value, other_instance: bool, out: &mut Vec<Step>) {
        self.written.insert(field.clone());
        out.push(Step::Write {
            field,
            line: self.line(node),
            value,
            other_instance,
        });
    }

    pub(super) fn assign(&mut self, node: Node, target: Node, value: Option<Node>, out: &mut Vec<Step>) {
        if let Some(name) = target
            .text("name")
            .filter(|name| target.is("Identifier") && self.local(name))
        {
            out.push(Step::Forget(name.into_owned()));
        }
        let field = self.field_of(target);
        if field.is_none() {
            if target.flag("computed") && target.node("object").is_some_and(|it| it.is("ThisExpression")) {
                self.reflective = true;
            }
            self.within(node, target, out);
            self.expression(target, out);
        }
        let plain = node.text("operator").is_some_and(|it| it == "=");
        if let Some((field, _)) = field.as_ref().filter(|_| !plain) {
            out.push(Step::Read(field.clone()));
        }
        let operator = node.text("operator").unwrap_or_default();
        let conditional = ["&&=", "||=", "??="].contains(&operator.as_ref());
        let mut taken = Vec::new();
        let steps = if conditional { &mut taken } else { &mut *out };
        if let Some(value) = value {
            self.expression(value, steps);
        }
        if let Some((field, other)) = field.filter(|_| !self.component) {
            let value = value.filter(|_| plain).map_or(Value::Opaque, |value| self.value(value));
            self.accounted.insert(target.index);
            self.write(node, field, value, other, steps);
        }
        if conditional {
            out.push(Step::Branch(taken, Vec::new()));
        }
    }

    pub(super) fn within(&mut self, node: Node, target: Node, out: &mut Vec<Step>) {
        let mut current = target;
        loop {
            let holder = match current.kind() {
                "MemberExpression" => current.node("object"),
                kind if kind.starts_with("TS") || kind == "ParenthesizedExpression" => current.node("expression"),
                _ => None,
            };
            let Some(holder) = holder else { return };
            current = holder;
            if let Some((field, other)) = self.field_of(current) {
                self.accounted.insert(current.index);
                let by = "=".to_string();
                self.write(node, field, Value::Changed { by }, other, out);
                return;
            }
        }
    }

    /// A call of a state's setter, with the new value or with a function that works it out.
    pub(super) fn set_state(&mut self, node: Node, field: String, out: &mut Vec<Step>) {
        let arguments = node.nodes("arguments");
        let value = match arguments.first() {
            None => Value::Null,
            Some(first) if first.kind().ends_with("FunctionExpression") => Value::Opaque,
            Some(first) => self.value(*first),
        };
        for argument in arguments {
            self.expression(argument, out);
        }
        self.write(node, field, value, false, out);
    }
}
