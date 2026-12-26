use super::super::scope::{File, method_on};
use super::{Followed, Value};
use crate::rust::rules::support::{View, arguments, callee};
use std::collections::HashSet;

const KEEPS_RESULT: &[&str] = &[
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
    "map",
    "inspect",
    "inspect_err",
    "and_then",
    "as_ref",
    "as_mut",
    "boxed",
    "instrument",
    "into_future",
];
const KEEPS_OPTION: &[&str] = &[
    "flatten", "map", "and_then", "filter", "as_ref", "as_mut", "as_deref", "cloned", "copied", "inspect", "take",
];
const STOPS: &[&str] = &["unwrap", "expect", "unwrap_unchecked"];
const REFILLS: &[&str] = &[
    "unwrap_or",
    "unwrap_or_default",
    "unwrap_or_else",
    "map_or",
    "map_or_else",
    "map_or_default",
];
const TELLS: &[&str] = &[
    "println", "eprintln", "print", "eprint", "format", "write", "writeln", "log", "trace", "debug", "info", "warn",
    "error", "event", "anyhow", "eyre", "json",
];
const CHECKS: &[&str] = &["assert", "assert_eq", "assert_ne", "panic", "unreachable"];

pub struct Follower<'a, 'f> {
    pub file: &'a File<'f>,
    pub home: u32,
    pub from: u32,
    pub found: Followed,
    pub(super) seen: HashSet<(u32, bool)>,
}

pub(super) enum Step {
    On(u32, Value),
    End,
}

impl<'a, 'f> Follower<'a, 'f> {
    pub fn new(file: &'a File<'f>, home: u32, from: u32) -> Follower<'a, 'f> {
        Follower {
            file,
            home,
            from,
            found: Followed::default(),
            seen: HashSet::new(),
        }
    }

    pub fn follow(&mut self, node: u32, value: Value) {
        let (mut at, mut value) = (node, value);
        while let Step::On(next, changed) = self.step(at, value) {
            (at, value) = (next, changed);
        }
    }

    pub(super) fn lose(&mut self, value: Value) -> Step {
        self.found.is_unclear |= value == Value::Result;
        self.found.is_used = true;
        Step::End
    }

    pub(super) fn pass(&mut self) -> Step {
        self.found.is_passed = true;
        Step::End
    }

    fn stop(&mut self) -> Step {
        self.found.is_stopped = true;
        Step::End
    }

    fn step(&mut self, at: u32, value: Value) -> Step {
        let view = &self.file.view;
        let Some(outer) = view.parent(at) else {
            return self.lose(value);
        };
        if let Some(call) = method_on(view, at) {
            return self.method(call, value);
        }
        if self.passes_on(at, outer) {
            return Step::On(outer, value);
        }
        match view.kind(outer) {
            "await_expression" => {
                self.found.is_awaited = true;
                Step::On(outer, value)
            }
            "field_expression" | "index_expression" if value != Value::Result => Step::On(outer, value),
            "unary_expression" => match (view.marks(outer), value) {
                ("!", Value::Truth { good }) => Step::On(outer, Value::Truth { good: !good }),
                (_, Value::Result) => self.lose(value),
                _ => Step::On(outer, value),
            },
            "try_expression" if value == Value::Default => Step::End,
            "try_expression" if value == Value::Handed => self.lose(Value::Result),
            "try_expression" => self.pass(),
            "binary_expression" => self.compared(outer, value),
            "let_chain" => self.condition(outer, value, true),
            "if_expression" => self.decide(outer, value, false),
            "while_expression" if self.file.is_field(at, "condition") => self.decide(outer, value, false),
            "let_condition" => self.condition(outer, value, false),
            "match_expression" => {
                self.found.is_used = true;
                self.choose(outer, value)
            }
            "token_tree" => self.in_macro(outer, value),
            "expression_statement" => Step::End,
            "else_clause" => view.parent(outer).map_or(Step::End, |choice| Step::On(choice, value)),
            "match_arm" if self.file.is_field(at, "value") => {
                let matched = view.parent(outer).and_then(|body| view.parent(body));
                matched.map_or(Step::End, |matched| Step::On(matched, value))
            }
            _ => self.handed(at, outer, value),
        }
    }

    /// Whether the value of `at` is the value of the node around it as well.
    fn passes_on(&self, at: u32, outer: u32) -> bool {
        match self.file.view.kind(outer) {
            "parenthesized_expression"
            | "reference_expression"
            | "type_cast_expression"
            | "string_content"
            | "string_literal"
            | "raw_string_literal" => true,
            "expression_statement" => self.file.is_tail(outer),
            "if_expression" => !self.file.is_field(at, "condition"),
            _ => false,
        }
    }

    /// Follows a value that a name, a call, an answer or a larger value takes.
    fn handed(&mut self, at: u32, outer: u32, value: Value) -> Step {
        match self.file.view.kind(outer) {
            "let_declaration" => self.held(outer, value),
            "assignment_expression" | "compound_assignment_expr" => self.assigned(at, outer, value),
            "arguments" => self.given(at, outer, value),
            "block" if self.file.is_tail(at) => self.leaves_block(outer, value),
            "return_expression" => self.leaves(value, self.in_home(outer)),
            "closure_expression" | "async_block" => self.leaves(value, outer == self.home),
            "field_initializer" | "tuple_expression" | "array_expression" | "shorthand_field_initializer" => {
                self.found.is_told |= matches!(value, Value::Option { .. } | Value::Truth { .. });
                self.lose(value)
            }
            _ => self.lose(value),
        }
    }

    fn in_home(&self, node: u32) -> bool {
        self.file.bindings.body(node).is_some_and(|body| body.node == self.home)
    }

    fn method(&mut self, call: u32, value: Value) -> Step {
        let view = &self.file.view;
        let name = callee(view, call).unwrap_or_default();
        match value {
            Value::Result if KEEPS_RESULT.contains(&name) => Step::On(call, value),
            Value::Result | Value::Option { .. } if STOPS.contains(&name) => self.stop(),
            Value::Result | Value::Option { .. } if REFILLS.contains(&name) => self.refilled(call, name),
            Value::Result => match name {
                "ok" => Step::On(call, Value::Option { failed_is_none: true }),
                "err" => Step::On(call, Value::Option { failed_is_none: false }),
                "is_ok" | "is_ok_and" => Step::On(call, Value::Truth { good: true }),
                "is_err" => Step::On(call, Value::Truth { good: false }),
                "is_err_and" => Step::On(call, Value::Default),
                _ => self.lose(value),
            },
            Value::Option { failed_is_none } => match name {
                "is_some" | "is_some_and" => Step::On(call, Value::Truth { good: failed_is_none }),
                "is_none" => Step::On(call, Value::Truth { good: !failed_is_none }),
                "ok_or" | "ok_or_else" | "context" | "with_context" if failed_is_none => Step::On(call, Value::Result),
                _ if KEEPS_OPTION.contains(&name) => Step::On(call, value),
                _ => Step::On(call, Value::Default),
            },
            Value::Truth { good } if matches!(name, "then" | "then_some") => {
                Step::On(call, Value::Option { failed_is_none: good })
            }
            Value::Truth { .. } | Value::Default => Step::On(call, Value::Default),
            Value::Handed => Step::On(call, value),
            Value::Flag => Step::On(call, value),
        }
    }

    fn refilled(&mut self, call: u32, name: &str) -> Step {
        let view = &self.file.view;
        let given = arguments(view, call);
        let ends = given.first().is_some_and(|handler| {
            view.below(*handler).any(|inner| {
                let text = view.text(inner);
                let stops = view.kind(inner) == "macro_invocation"
                    && ["panic", "unreachable"].iter().any(|name| text.starts_with(name));
                stops || view.kind(inner) == "call_expression" && matches!(callee(view, inner), Some("exit" | "abort"))
            })
        });
        if ends {
            return self.stop();
        }
        let handled = given.first().into_iter().flat_map(|handler| view.below(*handler));
        self.found
            .handlers
            .extend(handled.filter(|inner| view.kind(*inner) == "call_expression"));
        let first = given.first().map_or("", |first| view.text(*first));
        match first {
            "false" if name == "map_or" => Step::On(call, Value::Truth { good: true }),
            "true" if name == "map_or" => Step::On(call, Value::Truth { good: false }),
            _ => Step::On(call, Value::Default),
        }
    }

    fn held(&mut self, holder: u32, value: Value) -> Step {
        let view = &self.file.view;
        let Some(pattern) = view.field(holder, "pattern") else {
            return Step::End;
        };
        if let Some(alternative) = view.field(holder, "alternative") {
            self.found.is_used = true;
            let is_good = matches!(view.text(pattern).split('(').next(), Some("Ok" | "Some" | "true"));
            if is_good && !value.is_plain() {
                let choice = super::Choice {
                    failed: vec![Some(alternative)],
                    worked: vec![None],
                    is_one_enough: false,
                };
                self.found.choices.insert(holder, choice);
            } else {
                self.found.asked.push(holder);
            }
            return Step::End;
        }
        if view.kind(pattern) != "identifier" {
            return self.lose(value);
        }
        self.read_again(pattern, value);
        Step::End
    }

    pub fn read_again(&mut self, binding: u32, value: Value) {
        if !self.seen.insert((binding, value == Value::Result)) {
            return;
        }
        let from = self.file.start(self.from);
        for read in self
            .file
            .reads_of(binding)
            .iter()
            .filter(|read| self.file.start(**read) > from)
        {
            self.follow(*read, value);
        }
    }

    fn assigned(&mut self, at: u32, outer: u32, value: Value) -> Step {
        let view = &self.file.view;
        if !self.file.is_field(at, "right") {
            return Step::End;
        }
        let Some(left) = view.field(outer, "left").filter(|left| view.text(*left) != "_") else {
            return Step::End;
        };
        self.found.is_used = true;
        if value == Value::Result {
            return self.lose(value);
        }
        let root = view.below(left).find_map(|node| self.file.bindings.resolve(node));
        if let Some(binding) = root {
            self.read_again(binding.node, Value::Flag);
        }
        Step::End
    }

    fn given(&mut self, at: u32, list: u32, value: Value) -> Step {
        let view: &View = &self.file.view;
        let Some(call) = view.parent(list) else {
            return self.lose(value);
        };
        match callee(view, call).unwrap_or_default() {
            "drop" => Step::End,
            "Ok" | "Some" if matches!(value, Value::Option { .. } | Value::Truth { .. }) => Step::On(call, value),
            "Err" if value != Value::Result => Step::On(call, Value::Result),
            _ => {
                self.found.is_used |= at != call;
                self.lose(value)
            }
        }
    }

    fn in_macro(&mut self, tokens: u32, value: Value) -> Step {
        let view = &self.file.view;
        let owner = view
            .parent(tokens)
            .filter(|owner| view.kind(*owner) == "macro_invocation");
        let name = owner
            .and_then(|owner| view.field(owner, "macro"))
            .map_or("", |name| view.text(name));
        let last = name.rsplit("::").next().unwrap_or(name).trim_start_matches("debug_");
        if matches!(last, "ensure" | "bail") {
            self.pass()
        } else if CHECKS.contains(&last) {
            self.stop()
        } else if TELLS.contains(&last) {
            Step::End
        } else {
            self.lose(value)
        }
    }

    fn leaves_block(&mut self, block: u32, value: Value) -> Step {
        let view = &self.file.view;
        match view.parent(block) {
            Some(outer) if view.kind(outer) == "function_item" => self.leaves(value, outer == self.home),
            Some(_) => Step::On(block, value),
            None => self.lose(value),
        }
    }

    fn leaves(&mut self, value: Value, is_home: bool) -> Step {
        self.found.is_used = true;
        match value {
            _ if !is_home => return self.lose(value),
            Value::Handed => {
                let view = &self.file.view;
                self.found.is_passed =
                    view.kind(self.home) != "function_item" || view.field(self.home, "return_type").is_some();
            }
            Value::Result => self.found.is_passed = true,
            Value::Option { .. } | Value::Truth { .. } | Value::Flag => self.found.is_told = true,
            Value::Default => {}
        }
        Step::End
    }
}
