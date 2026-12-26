use super::Walk;
use super::values::{OTHER, Value, What};
use crate::rust::rules::support::{arguments, callee};

impl Walk<'_, '_> {
    pub fn apart(&mut self, body: u32) -> Value {
        let before = self.copied();
        let loops = std::mem::take(&mut self.loops);
        self.closures.push(None);
        let value = self.eval(body);
        self.loops = loops;
        let ended = self.closures.pop().flatten();
        let is_open = !self.state.is_over;
        if self.outcome.is_kept {
            return OTHER;
        }
        let state = std::mem::take(&mut self.state);
        let inner = match ended {
            Some(ended) => state.joined(ended.reopened()),
            None => state,
        };
        let is_lost = inner.is_over && (inner.is_hit && !before.is_hit);
        self.state = if is_lost { inner } else { inner.joined(before) };
        if is_open { value } else { OTHER }
    }

    fn of_block(&mut self, node: u32) -> Value {
        let depth = self.state.depth();
        let mut value = OTHER;
        for child in self.view.children(node).to_vec() {
            value = self.eval(child);
        }
        self.state.leave(depth);
        let is_statement = self
            .view
            .children(node)
            .last()
            .is_some_and(|last| self.view.text(*last).ends_with(';'));
        if is_statement { OTHER } else { value }
    }

    pub fn each(&mut self, node: u32) -> Vec<Value> {
        let children = self.view.children(node).to_vec();
        children.into_iter().map(|child| self.eval(child)).collect()
    }

    fn plain(&mut self, node: u32) -> Value {
        let values = self.each(node);
        if values.iter().any(Value::is_due_failure) {
            self.keeps();
        }
        if values.iter().any(|value| value.is(What::Built)) {
            Value::due(What::Built)
        } else {
            OTHER
        }
    }

    pub fn step(&mut self, node: u32) -> Value {
        let view = self.view;
        let inner = view.children(node).last().copied();
        match view.kind(node) {
            "block" | "else_clause" | "unsafe_block" => self.of_block(node),
            "expression_statement" => self.eval_some(inner),
            "if_expression" | "match_expression" => self.branch(node, false),
            "let_declaration"
            | "assignment_expression"
            | "compound_assignment_expr"
            | "for_expression"
            | "while_expression"
            | "loop_expression"
            | "break_expression"
            | "continue_expression"
            | "return_expression" => {
                self.flow(node);
                OTHER
            }
            "closure_expression" => view.field(node, "body").map_or(OTHER, |body| self.apart(body)),
            "async_block" => inner.map_or(OTHER, |body| self.apart(body)),
            "function_item" | "macro_definition" | "use_declaration" | "struct_item" | "impl_item" => OTHER,
            _ => self.expression(node),
        }
    }

    fn eval_some(&mut self, node: Option<u32>) -> Value {
        node.map_or(OTHER, |node| self.eval(node))
    }

    /// Walks a statement that has no value.
    fn flow(&mut self, node: u32) {
        let view = self.view;
        match view.kind(node) {
            "let_declaration" => self.of_let(node),
            "for_expression" => {
                let value = self.eval_some(view.field(node, "value"));
                match view.field(node, "body") {
                    Some(body) if value.is(What::Empty) => self.skips(body),
                    _ if value.is(What::Failed) => self.keeps(),
                    _ => self.of_loop(node, false),
                }
            }
            "while_expression" => {
                let depth = self.state.depth();
                let condition = view.field(node, "condition");
                let found = condition.map_or(OTHER, |condition| self.decide(condition));
                match view.field(node, "body") {
                    Some(body) if found.is(What::Empty) => self.skips(body),
                    _ => self.of_loop(node, false),
                }
                self.state.leave(depth);
            }
            "loop_expression" => self.of_loop(node, true),
            "break_expression" | "continue_expression" => {
                self.each(node);
                self.leaves_the_loop();
            }
            "return_expression" => {
                if let Some(inner) = view.children(node).last() {
                    self.answer(*inner);
                }
                if !self.state.is_over {
                    self.ends(None, OTHER);
                }
            }
            _ => self.of_assignment(node),
        }
    }

    fn expression(&mut self, node: u32) -> Value {
        let view = self.view;
        let inner = view.children(node).last().copied();
        match view.kind(node) {
            "try_expression" => {
                let value = self.eval_some(inner);
                self.tried(node, value)
            }
            "await_expression" => {
                let value = self.eval_some(inner);
                self.effect(node, value)
            }
            "parenthesized_expression" | "reference_expression" => self.eval_some(inner),
            "type_cast_expression" | "field_initializer" => self.eval_some(view.field(node, "value")),
            "unary_expression" => {
                let value = self.eval_some(inner);
                if view.marks(node) == "!" { value.not() } else { value }
            }
            "binary_expression" => self.binary(node),
            "identifier" if view.text(node) == "None" => self.literal(node),
            "identifier" => self.state.get(view.text(node)),
            "field_expression" => {
                let value = self.eval_some(view.field(node, "value"));
                if value.what == What::Reason { value } else { OTHER }
            }
            "call_expression" => {
                let value = self.call(node);
                self.effect(node, value)
            }
            "macro_invocation" => self.macro_call(node),
            "base_field_initializer" => {
                let value = self.eval_some(inner);
                if value.is(What::Empty) {
                    Value::due(What::Built)
                } else {
                    value
                }
            }
            "shorthand_field_initializer" => {
                let value = self.state.get(view.text(node));
                let kept = value.is(What::Built) || value.what == What::Reason;
                if kept { value } else { OTHER }
            }
            kind if kind.ends_with("literal") || kind == "scoped_identifier" => self.literal(node),
            _ => match self.literal(node) {
                OTHER => self.plain(node),
                found => found,
            },
        }
    }

    pub fn tried(&mut self, node: u32, value: Value) -> Value {
        if node == self.site.node {
            return self.effect(node, OTHER);
        }
        if value.is(What::Empty) && self.keeps_an_empty_answer(node) {
            return value;
        }
        let is_failure = matches!(value.what, What::Failed | What::Raised | What::Empty) && value.due;
        if is_failure {
            self.ends(None, value);
            self.state.is_over = true;
            return OTHER;
        }
        value
    }

    fn keeps_an_empty_answer(&self, tried: u32) -> bool {
        let inner = |node: u32| self.view.children(node).last().copied();
        let call = inner(tried).map(|call| match self.view.kind(call) {
            "await_expression" => inner(call).unwrap_or(call),
            _ => call,
        });
        let name = call.and_then(|call| callee(self.view, call));
        name.is_some_and(|name| name.starts_with("try_") || ["collect", "sum", "transpose"].contains(&name))
    }

    pub fn given_values(&mut self, call: u32) -> Vec<Value> {
        arguments(self.view, call)
            .into_iter()
            .map(|given| self.eval(given))
            .collect()
    }
}
