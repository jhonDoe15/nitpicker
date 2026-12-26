use super::Walk;
use super::values::patterns::{fits, given, is_of_an_option};
use super::values::{Fits, OTHER, Value, What};
use crate::wording::has_word;

const EMPTY_TEXTS: &[&str] = &[
    "false",
    "0",
    "[]",
    "None",
    "vec![]",
    "json!({})",
    "json!([])",
    "serde_json::json!({})",
    "Value::Null",
    "&[]",
];
const EMPTY_ENDS: &[&str] = &["::new()", "::default()"];
const TROUBLE: &[&str] = &[
    "failed",
    "failure",
    "error",
    "errored",
    "incomplete",
    "partial",
    "degraded",
    "broken",
];
const COMPLETE: &[&str] = &[
    "ok",
    "complete",
    "completed",
    "success",
    "successful",
    "whole",
    "healthy",
    "all",
];
const LISTS: &[&str] = &[
    "Vec", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque", "IndexMap", "Map",
];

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
        let Some(pattern) = self.view.field(declaration, "pattern") else {
            return;
        };
        for (name, value) in given(self.view, pattern, value) {
            self.state.bind(name, value);
        }
    }

    pub fn of_let(&mut self, node: u32) {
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
            if value.is(What::Failed) && is_of_an_option(view, pattern) {
                self.keeps();
                return;
            }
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
            let before = self.copied();
            self.eval(other);
            self.state = if self.state.is_hit && !before.is_hit {
                self.state.clone()
            } else {
                before
            };
        }
        self.binds(node, value);
    }

    pub fn of_assignment(&mut self, node: u32) {
        let view = self.view;
        let Some((left, right)) = view.field(node, "left").zip(view.field(node, "right")) else {
            return;
        };
        let value = self.eval(right);
        if value.is(What::Raised) || value.is(What::Failed) && self.view.kind(left) != "identifier" {
            self.keeps();
            return;
        }
        let Some(name) = self.root(left) else { return };
        if self.state.because.is_some() && self.notes_trouble(node, name, view.text(right)) {
            self.keeps();
            return;
        }
        let held = self.state.get(name);
        let is_plain = view.kind(node) == "assignment_expression" && view.kind(left) == "identifier";
        let next = if is_plain {
            Value {
                due: value.due || self.state.because.is_some() && value.what != What::Other,
                ..value
            }
        } else if held.is(What::Empty) || held.is(What::Built) {
            Value::due(What::Built)
        } else if view.kind(node) == "compound_assignment_expr" && self.state.because.is_some() {
            Value::due(What::Full)
        } else {
            return;
        };
        self.state.set(name, next);
    }

    fn notes_trouble(&self, assignment: u32, name: &str, value: &str) -> bool {
        let view = self.view;
        let is_noted = match value {
            "true" => has_word(name, TROUBLE),
            "false" => has_word(name, COMPLETE),
            _ => false,
        };
        let end = view.nodes[assignment as usize].end;
        let mut later = view
            .below(self.function)
            .filter(|node| view.nodes[*node as usize].start >= end);
        is_noted && later.any(|node| view.kind(node) == "identifier" && view.text(node) == name)
    }
}
