use super::super::Walk;
use super::super::values::{OTHER, Value, What};
use super::{GROWS, is_heavy, is_silent_log};
use crate::rust::rules::support::arguments;

const STAYS_FAILED: &[&str] = &[
    "map",
    "and_then",
    "as_ref",
    "as_mut",
    "map_err",
    "inspect",
    "inspect_err",
    "copied",
    "cloned",
    "clone",
    "context",
    "with_context",
    "as_deref",
    "wrap_err",
    "wrap_err_with",
    "change_context",
    "attach_printable",
    "boxed",
    "flatten",
    "err_into",
    "map_ok",
    "instrument",
    "and",
    "transpose",
    "to_owned",
    "timeout",
];
const STAYS_EMPTY: &[&str] = &[
    "iter",
    "into_iter",
    "iter_mut",
    "drain",
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "cloned",
    "copied",
    "clone",
    "collect",
    "as_ref",
    "as_mut",
    "as_deref",
    "as_deref_mut",
    "as_slice",
    "to_vec",
    "to_owned",
    "take",
    "skip",
    "rev",
    "enumerate",
    "chunks",
    "keys",
    "values",
    "values_mut",
    "into_values",
    "into_keys",
    "and_then",
    "unwrap_or_default",
    "first",
    "last",
    "get",
    "find",
    "next",
    "nth",
    "pop",
    "max",
    "min",
    "max_by_key",
    "min_by_key",
    "find_map",
    "is_some",
    "any",
    "contains",
    "contains_key",
    "is_some_and",
    "ok",
    "len",
    "count",
    "sum",
    "transpose",
    "zip",
    "into_boxed_slice",
    "sorted",
    "buffer_unordered",
    "buffered",
    "try_collect",
    "inspect",
    "chunks_exact",
    "as_bool",
    "as_array",
    "as_object",
    "into_inner",
    "peekable",
    "then",
    "then_some",
    "get_mut",
    "is_ok",
];
const PER_ITEM: &[&str] = &[
    "map",
    "filter_map",
    "flat_map",
    "for_each",
    "try_for_each",
    "for_each_concurrent",
    "try_for_each_concurrent",
    "and_then",
    "inspect",
    "is_some_and",
    "any",
    "then",
];
const ASKS: &[&str] = &["kind", "code", "status", "downcast", "source", "root_cause", "db_error"];

impl Walk<'_, '_> {
    pub fn chained(&mut self, node: u32, on: u32, name: &str, value: Value) -> Value {
        if self.outcome.is_kept {
            return OTHER;
        }
        if value.due {
            match value.what {
                What::Failed => return self.on_failure(node, name, value),
                What::Reason => return self.on_reason(name, value),
                What::Empty => return self.on_nothing(node, on, name, value),
                What::Raised => return value,
                _ => {}
            }
        }
        let is_log = is_silent_log(self.view, node, name);
        let values = self.given_values(node);
        if values.iter().any(is_heavy) {
            if !is_log {
                self.keeps();
            }
            self.outcome.is_logged = true;
            return OTHER;
        }
        self.grows(on, name, value);
        if value.is(What::Built) { value } else { OTHER }
    }

    fn grows(&mut self, on: u32, name: &str, value: Value) {
        if !GROWS.contains(&name) {
            return;
        }
        let Some(root) = self.root(on) else { return };
        let held = self.state.get(root);
        if value.is(What::Empty) || held.is(What::Empty) || held.is(What::Built) {
            self.state.set(root, Value::due(What::Built));
        } else if held.what == What::Empty {
            let next = if self.state.because.is_some() {
                Value::due(What::Full)
            } else {
                OTHER
            };
            self.state.set(root, next);
        }
    }

    fn on_reason(&mut self, name: &str, value: Value) -> Value {
        if name.starts_with("is_") || name.starts_with("as_") || ASKS.iter().any(|ask| name.starts_with(ask)) {
            self.keeps();
        }
        value
    }

    fn fallback(&mut self, node: u32, given: Option<u32>) -> Value {
        let Some(given) = given else { return OTHER };
        let before = self.state.because.replace(node);
        let view = self.view;
        let depth = self.state.depth();
        let value = if view.kind(given) == "closure_expression" {
            let parameters = view.field(given, "parameters");
            for name in parameters
                .map(|list| crate::rust::rules::support::bound(view, list))
                .unwrap_or_default()
            {
                self.state.bind(name, Value::due(What::Reason));
            }
            view.field(given, "body").map_or(OTHER, |body| self.fallen(body))
        } else {
            self.eval(given)
        };
        self.state.leave(depth);
        self.state.because = before;
        Value {
            due: value.what != What::Other,
            ..value
        }
    }

    fn fallen(&mut self, body: u32) -> Value {
        self.closures.push(None);
        let value = self.eval(body);
        if self.closures.pop().flatten().is_some() {
            self.keeps();
        }
        value
    }

    fn on_failure(&mut self, node: u32, name: &str, value: Value) -> Value {
        let given = arguments(self.view, node);
        let field = self.view.field(node, "function").and_then(|function| {
            let inner = self.view.field(function, "function").unwrap_or(function);
            self.view.field(inner, "field")
        });
        let at = field.unwrap_or(node);
        if STAYS_FAILED.contains(&name) {
            return value;
        }
        match name {
            "ok" | "is_ok" | "is_ok_and" | "iter" | "into_iter" => {
                self.drops(at, name != "iter" && name != "into_iter");
                Value::due(What::Empty)
            }
            "is_err" => {
                self.drops(at, true);
                Value::due(What::Full)
            }
            "unwrap" | "expect" => {
                self.state.is_over = true;
                OTHER
            }
            "unwrap_or_default" => {
                self.drops(at, false);
                Value::due(What::Empty)
            }
            "unwrap_or" | "map_or" => {
                let is_certain = given.first().is_some_and(|first| self.view.text(*first) == "None");
                self.drops(at, is_certain);
                self.fallback(node, given.first().copied())
            }
            "unwrap_or_else" | "map_or_else" | "or_else" => {
                let first = given.first().copied();
                if first.is_some_and(|first| self.is_option_closure(first)) {
                    self.keeps();
                    return OTHER;
                }
                let is_closure = first.is_some_and(|first| self.view.kind(first) == "closure_expression");
                self.drops(at, is_closure);
                self.fallback(node, first)
            }
            "or" => {
                self.drops(at, false);
                self.fallback(node, given.first().copied())
            }
            _ => {
                self.keeps();
                OTHER
            }
        }
    }

    fn on_nothing(&mut self, node: u32, on: u32, name: &str, value: Value) -> Value {
        if name == "chain" {
            self.given_values(node);
            return Value::due(What::Built);
        }
        if GROWS.contains(&name) {
            self.given_values(node);
            self.grows(on, name, value);
            return OTHER;
        }
        if STAYS_EMPTY.contains(&name) || PER_ITEM.contains(&name) {
            for given in arguments(self.view, node)
                .into_iter()
                .filter(|_| PER_ITEM.contains(&name))
            {
                self.skips(given);
            }
            return value;
        }
        match name {
            "is_none" | "is_empty" | "all" | "is_none_or" => Value::due(What::Full),
            "ok_or" | "ok_or_else" | "context" | "with_context" => Value::due(What::Raised),
            "unwrap" | "expect" => {
                self.state.is_over = true;
                OTHER
            }
            "unwrap_or" | "unwrap_or_else" | "map_or" | "map_or_else" | "or" | "or_else" | "get_or_insert_with" => {
                self.fallback(node, self.first_given(node))
            }
            _ => {
                self.given_values(node);
                OTHER
            }
        }
    }
}
