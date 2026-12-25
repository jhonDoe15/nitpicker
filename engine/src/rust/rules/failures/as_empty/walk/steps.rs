use super::values::patterns::{fits, given};
use super::values::{Fits, OTHER, Value, What};
use super::Walk;
use crate::rust::rules::support::{arguments, callee};

const EMPTY_TEXTS: &[&str] =
    &["false", "0", "[]", "None", "vec![]", "json!({})", "json!([])", "serde_json::json!({})", "Value::Null", "&[]"];
const EMPTY_ENDS: &[&str] = &["::new()", "::default()"];
const LISTS: &[&str] = &["Vec", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque", "IndexMap", "Map"];

impl Walk<'_, '_> {
    pub fn literal(&self, node: u32) -> Value {
        let text = self.view.text(node);
        if text == "true" {
            return Value::plain(What::Full);
        }
        let is_named = EMPTY_ENDS.iter().any(|end| {
            text.strip_suffix(end).is_some_and(|path| {
                let bare: String = path.split("::<").next().unwrap_or(path).to_string();
                let last = bare.rsplit("::").next().unwrap_or_default().to_string();
                *end == "::default()" && !path.contains('(') && last != "String" || LISTS.contains(&last.as_str())
            })
        });
        let is_empty = EMPTY_TEXTS.contains(&text) || is_named;
        if is_empty { Value::plain(What::Empty) } else { OTHER }
    }

    pub fn binds(&mut self, declaration: u32, value: Value) {
        let Some(pattern) = self.view.field(declaration, "pattern") else { return };
        for (name, value) in given(self.view, pattern, value) {
            self.state.bind(name, value);
        }
    }

    fn of_let(&mut self, node: u32) {
        let view = self.view;
        let value = view.field(node, "value").map_or(OTHER, |value| self.eval(value));
        if self.state.is_over {
            return;
        }
        if value.is(What::Raised) {
            self.keeps();
            return;
        }
        let pattern = view.field(node, "pattern");
        if let Some((other, pattern)) = view.field(node, "alternative").zip(pattern).filter(|_| value.due) {
            if value.is(What::Failed) {
                self.drops(pattern, true);
            }
            if fits(view, pattern, value) == Fits::No {
                self.state.because = Some(node);
                self.eval(other);
                self.state.is_over = true;
                return;
            }
        } else if let Some(other) = view.field(node, "alternative") {
            let before = self.state.clone();
            self.eval(other);
            self.state = if self.state.is_hit && !before.is_hit { self.state.clone() } else { before };
        }
        self.binds(node, value);
    }

    fn of_assignment(&mut self, node: u32) {
        let view = self.view;
        let Some((left, right)) = view.field(node, "left").zip(view.field(node, "right")) else { return };
        let value = self.eval(right);
        if value.is(What::Raised) || value.is(What::Failed) && self.view.kind(left) != "identifier" {
            self.keeps();
            return;
        }
        let Some(name) = self.root(left) else { return };
        let held = self.state.get(name);
        let is_plain = view.kind(node) == "assignment_expression" && view.kind(left) == "identifier";
        let next = if is_plain {
            Value { due: value.due || self.state.because.is_some() && value.what != What::Other, ..value }
        } else if held.is(What::Empty) || held.is(What::Built) {
            Value::due(What::Built)
        } else if view.kind(node) == "compound_assignment_expr" && self.state.because.is_some() {
            Value::due(What::Full)
        } else {
            return;
        };
        self.state.set(name, next);
    }

    pub fn apart(&mut self, body: u32) -> Value {
        let before = self.state.clone();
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

    fn of_loop(&mut self, node: u32, is_endless: bool) {
        let Some(body) = self.view.field(node, "body") else { return };
        let (before, depth) = (self.state.clone(), self.state.depth());
        if let Some(pattern) = self.view.field(node, "pattern") {
            given(self.view, pattern, OTHER).into_iter().for_each(|(name, value)| self.state.bind(name, value));
        }
        self.loops.push(None);
        self.eval(body);
        self.state.leave(depth);
        let left = self.loops.pop().flatten();
        if is_endless && left.is_none() {
            if self.state.is_hit && !self.outcome.is_kept {
                self.outcome.is_endless = true;
                let events = std::mem::take(&mut self.state.events);
                self.outcome.paths.push(events);
            }
            self.state.is_over = true;
            return;
        }
        let state = std::mem::take(&mut self.state);
        self.state = match left {
            Some(left) => state.joined(left.reopened()),
            None => state,
        };
        if !is_endless && !self.outcome.is_kept {
            let is_lost = self.state.is_over && self.state.is_hit && !before.is_hit;
            let state = std::mem::take(&mut self.state);
            self.state = if is_lost { state } else { state.joined(before) };
        }
    }

    fn leaves_the_loop(&mut self) {
        if let Some(frame) = self.loops.last_mut() {
            let state = self.state.clone();
            *frame = Some(frame.take().map_or_else(|| state.clone(), |held| held.joined(state.clone())));
        }
        self.state.is_over = true;
    }

    fn of_block(&mut self, node: u32) -> Value {
        let depth = self.state.depth();
        let mut value = OTHER;
        for child in self.view.children(node).to_vec() {
            value = self.eval(child);
        }
        self.state.leave(depth);
        let is_statement = self.view.children(node).last().is_some_and(|last| self.view.text(*last).ends_with(';'));
        if is_statement { OTHER } else { value }
    }

    pub fn each(&mut self, node: u32) -> Vec<Value> {
        let children = self.view.children(node).to_vec();
        children.into_iter().map(|child| self.eval(child)).collect()
    }

    fn plain(&mut self, node: u32) -> Value {
        let is_reason = |value: &Value| matches!(value.what, What::Failed | What::Reason | What::Raised) && value.due;
        let values = self.each(node);
        if values.iter().any(is_reason) {
            self.keeps();
        }
        if values.iter().any(|value| value.is(What::Built)) { Value::due(What::Built) } else { OTHER }
    }

    pub fn step(&mut self, node: u32) -> Value {
        let view = self.view;
        let inner = view.children(node).last().copied();
        match view.kind(node) {
            "block" | "else_clause" | "unsafe_block" => self.of_block(node),
            "expression_statement" => inner.map_or(OTHER, |inner| self.eval(inner)),
            "let_declaration" => {
                self.of_let(node);
                OTHER
            }
            "if_expression" | "match_expression" => self.branch(node, false),
            "for_expression" => {
                let value = view.field(node, "value").map_or(OTHER, |value| self.eval(value));
                match view.field(node, "body") {
                    Some(body) if value.is(What::Empty) => self.skips(body),
                    _ if value.is(What::Failed) => self.keeps(),
                    _ => self.of_loop(node, false),
                }
                OTHER
            }
            "while_expression" => {
                let depth = self.state.depth();
                let found = view.field(node, "condition").map_or(OTHER, |condition| self.decide(condition));
                match view.field(node, "body") {
                    Some(body) if found.is(What::Empty) => self.skips(body),
                    _ => self.of_loop(node, false),
                }
                self.state.leave(depth);
                OTHER
            }
            "loop_expression" => {
                self.of_loop(node, true);
                OTHER
            }
            "break_expression" | "continue_expression" => {
                self.each(node);
                self.leaves_the_loop();
                OTHER
            }
            "return_expression" => {
                if let Some(inner) = inner {
                    self.answer(inner);
                }
                if !self.state.is_over {
                    self.ends(None, OTHER);
                }
                OTHER
            }
            "assignment_expression" | "compound_assignment_expr" => {
                self.of_assignment(node);
                OTHER
            }
            "closure_expression" => view.field(node, "body").map_or(OTHER, |body| self.apart(body)),
            "async_block" => inner.map_or(OTHER, |body| self.apart(body)),
            "try_expression" => {
                let value = inner.map_or(OTHER, |inner| self.eval(inner));
                self.tried(node, value)
            }
            "await_expression" => {
                let value = inner.map_or(OTHER, |inner| self.eval(inner));
                self.effect(node, value)
            }
            "parenthesized_expression" | "reference_expression" | "type_cast_expression" => {
                let first = if view.kind(node) == "type_cast_expression" { view.field(node, "value") } else { inner };
                first.map_or(OTHER, |first| self.eval(first))
            }
            "unary_expression" => {
                let value = inner.map_or(OTHER, |inner| self.eval(inner));
                if view.marks(node) == "!" { value.not() } else { value }
            }
            "binary_expression" => self.binary(node),
            "identifier" if view.text(node) == "None" => self.literal(node),
            "identifier" => self.state.get(view.text(node)),
            "field_expression" => {
                let value = view.field(node, "value").map_or(OTHER, |value| self.eval(value));
                if value.what == What::Reason { value } else { OTHER }
            }
            "call_expression" => {
                let value = self.call(node);
                self.effect(node, value)
            }
            "macro_invocation" => self.macro_call(node),
            "base_field_initializer" => {
                let value = inner.map_or(OTHER, |inner| self.eval(inner));
                if value.is(What::Empty) { Value::due(What::Built) } else { value }
            }
            "shorthand_field_initializer" => {
                let value = self.state.get(view.text(node));
                if value.is(What::Built) || value.what == What::Reason { value } else { OTHER }
            }
            "field_initializer" => view.field(node, "value").map_or(OTHER, |value| self.eval(value)),
            "function_item" | "macro_definition" | "use_declaration" | "struct_item" | "impl_item" => OTHER,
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
        arguments(self.view, call).into_iter().map(|given| self.eval(given)).collect()
    }
}
