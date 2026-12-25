mod chained;
mod effects;

use super::Walk;
use super::values::{OTHER, Value, What};
use crate::rust::rules::failures::as_empty::calls::fate::macro_name;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use crate::wording::words;

pub const GROWS: &[&str] = &[
    "push",
    "insert",
    "extend",
    "append",
    "push_back",
    "push_front",
    "push_str",
    "remove",
    "retain",
    "entry",
    "insert_str",
    "extend_from_slice",
    "get_or_insert_with",
    "swap_remove",
];
pub const ENDS: &[&str] = &["bail", "panic", "unreachable", "todo", "unimplemented"];
pub const LOGS: &[&str] = &[
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
    "event",
    "println",
    "eprintln",
    "print",
    "eprint",
    "dbg",
    "span",
    "debug_span",
    "info_span",
    "warn_span",
    "error_span",
    "crit",
    "notice",
];
const LOG_WORDS: &[&str] = &[
    "log", "warn", "warning", "error", "debug", "info", "trace", "capture", "report", "eprintln",
];
const CHECKS: &[&str] = &["ensure", "assert", "debug_assert"];
const WRAPS: &[&str] = &["Json", "Box", "Arc", "Rc", "Some", "Ok", "Cow"];
const TOGETHER: &[&str] = &[
    "try_join_all",
    "join_all",
    "iter",
    "from_iter",
    "from",
    "into",
    "take",
    "replace",
    "swap",
];
const LEAVES: &[&str] = &["exit", "abort", "resume_unwind", "panic_any"];

fn is_silent_log(view: &View, call: u32, name: &str) -> bool {
    let first = words(name).into_iter().next().unwrap_or_default();
    let on = receiver(view, call).map_or("", |on| view.text(on));
    let last = on
        .rsplit(|letter: char| !letter.is_ascii_alphabetic())
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_logger = ["log", "logger", "sentry", "tracing"].iter().any(|name| last == *name);
    LOG_WORDS.contains(&first.as_str()) || is_logger
}

fn is_heavy(value: &Value) -> bool {
    matches!(value.what, What::Failed | What::Reason | What::Raised) && value.due
}

impl Walk<'_, '_> {
    pub fn call(&mut self, node: u32) -> Value {
        let view = self.view;
        let name = callee(view, node).unwrap_or_default();
        if let Some(on) = receiver(view, node) {
            let value = self.eval(on);
            if self.state.is_over {
                return OTHER;
            }
            return self.chained(node, on, name, value);
        }
        let known = self.literal(node);
        if known.what != What::Other {
            return known;
        }
        let path = view.field(node, "function").map_or("", |function| view.text(function));
        match name {
            "Err" => {
                self.given_values(node);
                return Value::due(What::Raised);
            }
            _ if LEAVES.contains(&name) => {
                self.state.is_over = true;
                return OTHER;
            }
            _ if is_silent_log(view, node, name) || name == "drop" => {
                self.outcome.is_logged |= self.state.is_hit;
                return OTHER;
            }
            _ => {}
        }
        let values = self.given_values(node);
        if values.iter().any(is_heavy) {
            if !(name == "Ok" && values[0].what == What::Reason) || self.state.is_hit {
                self.keeps();
            }
            return OTHER;
        }
        let [value] = values.as_slice() else { return OTHER };
        let head = path.split("::").next().unwrap_or_default();
        let wraps = WRAPS.contains(&name) || WRAPS.contains(&head) && name == "new";
        let is_wrapper = name == "Ok" || name != "Some" && wraps;
        let is_together = TOGETHER.contains(&name) && value.is(What::Empty);
        if is_wrapper || is_together || value.is(What::Built) {
            *value
        } else {
            OTHER
        }
    }

    pub fn macro_call(&mut self, node: u32) -> Value {
        let view = self.view;
        let known = self.literal(node);
        if known.what != What::Other {
            return known;
        }
        let name = macro_name(view, node);
        let parts = view
            .children(node)
            .iter()
            .filter(|child| view.kind(**child) == "token_tree");
        let parts: Vec<u32> = parts.flat_map(|tree| view.children(*tree).to_vec()).collect();
        match name {
            _ if LOGS.contains(&name) => {
                self.outcome.is_logged |= self.state.is_hit;
                OTHER
            }
            _ if ENDS.contains(&name) => {
                self.state.is_over = true;
                OTHER
            }
            _ if CHECKS.contains(&name) => {
                let value = parts.first().map_or(OTHER, |first| self.decide(*first));
                self.state.is_over |= value.is(What::Empty);
                OTHER
            }
            "matches" => self.matches(node, parts.first().copied()),
            "select" => {
                for part in parts {
                    let before = self.copied();
                    self.each(part);
                    let state = std::mem::take(&mut self.state);
                    self.state = state.joined(before);
                }
                OTHER
            }
            _ => {
                let held = parts.iter().map(|part| self.mentioned(*part)).find(is_heavy);
                if let Some(held) = held {
                    let is_text = ["format", "anyhow", "eyre", "json", "format_args", "concat"].contains(&name);
                    if held.what == What::Failed || !is_text {
                        self.keeps();
                    }
                    return Value::due(What::Reason);
                }
                for part in parts {
                    self.eval(part);
                }
                OTHER
            }
        }
    }

    fn mentioned(&self, region: u32) -> Value {
        let names = self
            .view
            .below(region)
            .filter(|node| self.view.kind(*node) == "identifier");
        names
            .map(|node| self.state.get(self.view.text(node)))
            .find(is_heavy)
            .unwrap_or(OTHER)
    }

    fn matches(&mut self, node: u32, first: Option<u32>) -> Value {
        let name = self.view.text(node);
        let asked = name.split_once('(').map_or("", |(_, rest)| rest);
        let head = asked
            .split(',')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_start_matches('&');
        let value = match first {
            Some(first) if self.view.kind(first) != "token_tree" && self.view.children(node).len() > 1 => {
                self.eval(first)
            }
            _ => self.state.get(head),
        };
        let pattern = asked.split_once(',').map_or("", |(_, pattern)| pattern.trim());
        match value.what {
            What::Failed if pattern.starts_with("Ok") => {
                self.drops(node, true);
                Value::due(What::Empty)
            }
            What::Failed | What::Reason => {
                self.keeps();
                OTHER
            }
            What::Empty if value.due && pattern.starts_with("Some") => value,
            _ => OTHER,
        }
    }

    pub fn binary(&mut self, node: u32) -> Value {
        let view = self.view;
        let Some((left, right)) = view.field(node, "left").zip(view.field(node, "right")) else {
            return OTHER;
        };
        let sign = view.marks(node);
        if ["&&", "||"].contains(&sign) {
            let one = self.decide(left);
            let two = self.decide(right);
            return if sign == "&&" { one.both(two) } else { one.either(two) };
        }
        let (one, two) = (self.eval(left), self.eval(right));
        if is_heavy(&one) || is_heavy(&two) {
            self.keeps();
            return OTHER;
        }
        let (value, other, sign) = match (one.due, two.due) {
            (true, false) => (one, view.text(right), sign),
            (false, true) => (two, view.text(left), turned(sign)),
            _ => return OTHER,
        };
        let is_one = other == "1";
        let is_none = matches!(other, "0" | "None" | "false" | "0i64" | "0_i64");
        let truth = match (value.what, sign) {
            (What::Empty, "==" | "<=") if is_none => true,
            (What::Empty, "!=" | ">" | "<") if is_none => false,
            (What::Empty, ">=") if is_one => false,
            (What::Empty, "<") if is_one => true,
            (What::Empty, "==") if other == "true" || is_one => false,
            (What::Empty, "!=") if other == "true" => true,
            (What::Full, ">" | "!=") if is_none => true,
            (What::Full, "==") if is_none => false,
            (What::Empty | What::Built, "+" | "-" | "|") => return Value::due(What::Built),
            _ => return OTHER,
        };
        Value::due(if truth { What::Full } else { What::Empty })
    }

    pub fn is_option_closure(&self, closure: u32) -> bool {
        let parameters = self.view.field(closure, "parameters");
        let text = parameters.map_or("", |parameters| self.view.text(parameters));
        self.view.kind(closure) == "closure_expression" && text.trim_matches('|').trim().is_empty()
    }

    fn first_given(&self, call: u32) -> Option<u32> {
        arguments(self.view, call).first().copied()
    }
}

fn turned(sign: &str) -> &str {
    match sign {
        "<" => ">",
        ">" => "<",
        "<=" => ">=",
        ">=" => "<=",
        same => same,
    }
}
