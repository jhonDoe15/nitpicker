use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};

const STEPS: usize = 4;

const CHECKS: &[&str] = &["valid", "check", "ensure", "assert", "verif", "allow", "permit"];

const LOOKS_AT_LETTERS: &[&str] = &["chars", "bytes", "matches", "parse", "retain", "is_match"];

const TELLS_LITTLE: &[&str] = &[
    "is_empty", "is_some", "is_none", "is_ok", "is_err", "is_null", "is_dir", "is_file",
];

const LEAVES: &[&str] = &["return", "continue", "break", "bail!", "panic!", "Err("];

pub fn checked(view: &View, bindings: &Bindings, value: u32, call: u32) -> bool {
    let Some(function) = outer_function(view, call) else {
        return false;
    };
    let mut subjects = Vec::new();
    paths(view, Some(bindings), value, STEPS, &mut subjects);
    let guard = Guard { view, subjects, call };
    view.below(function)
        .take_while(|node| *node < call)
        .any(|node| guard.checks(node))
}

struct Guard<'v, 'f> {
    view: &'v View<'f>,
    subjects: Vec<&'f str>,
    call: u32,
}

impl Guard<'_, '_> {
    fn checks(&self, node: u32) -> bool {
        let view = self.view;
        let done = view.nodes[node as usize].end <= view.nodes[self.call as usize].start;
        match view.kind(node) {
            "call_expression" => done && self.asked(node),
            "macro_invocation" => done && view.text(node).starts_with("matches!") && self.reads(node),
            "if_expression" => done && self.compared(node),
            "match_expression" => self.listed(node, done),
            _ => false,
        }
    }

    fn reads(&self, node: u32) -> bool {
        let mut read = Vec::new();
        paths(self.view, None, node, STEPS, &mut read);
        read.iter().any(|path| {
            let whole = |subject: &&str| {
                subject
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            };
            self.subjects.iter().any(whole)
        })
    }

    fn asked(&self, call: u32) -> bool {
        let view = self.view;
        let Some(name) = callee(view, call) else { return false };
        let given = arguments(view, call);
        let holds = receiver(view, call).is_some_and(|value| self.reads(value));
        if name == "contains" {
            let quote = |given: &u32| {
                let text = view.text(*given);
                text.contains("\\'") || (text.contains('"') && text.contains('\''))
            };
            return if holds {
                given.first().is_some_and(quote)
            } else {
                given.iter().any(|given| self.reads(*given))
            };
        }
        if LOOKS_AT_LETTERS.contains(&name) || name.starts_with("parse_") || name == "from_str" {
            return holds || given.iter().any(|given| self.reads(*given));
        }
        let asks = name
            .split('_')
            .any(|word| CHECKS.iter().any(|part| word.starts_with(part)))
            || (name.starts_with("is_") && !TELLS_LITTLE.contains(&name));
        asks && if given.is_empty() {
            holds
        } else {
            given.iter().any(|given| self.reads(*given))
        }
    }

    fn compared(&self, node: u32) -> bool {
        let view = self.view;
        let Some(condition) = view.field(node, "condition") else {
            return false;
        };
        let differs = view.below(condition).any(|inner| {
            view.nodes[inner as usize].marks == "!="
                && view.children(inner).iter().any(|side| text(view, *side))
                && self.reads(inner)
        });
        differs && view.field(node, "consequence").is_some_and(|body| leaves(view, body))
    }

    fn listed(&self, node: u32, done: bool) -> bool {
        let view = self.view;
        let Some(body) = view.field(node, "body") else {
            return false;
        };
        if !view.field(node, "value").is_some_and(|value| self.reads(value)) {
            return false;
        }
        let named = |arm: &u32| {
            view.field(*arm, "pattern")
                .is_some_and(|pattern| view.below(pattern).any(|inner| text(view, inner)))
        };
        let arms = view.children(body);
        if !done {
            return arms
                .iter()
                .take_while(|arm| **arm < self.call)
                .last()
                .is_some_and(named);
        }
        let mut others = arms.iter().filter(|arm| !named(arm)).peekable();
        others.peek().is_some() && arms.iter().any(named) && others.all(|arm| leaves(view, *arm))
    }
}

fn text(view: &View, node: u32) -> bool {
    view.kind(node) == "string_literal" && view.text(node) != "\"\""
}

fn leaves(view: &View, node: u32) -> bool {
    LEAVES.iter().any(|word| view.text(node).contains(word))
}

fn paths<'f>(view: &View<'f>, bindings: Option<&Bindings>, node: u32, steps: usize, found: &mut Vec<&'f str>) {
    match view.kind(node) {
        "field_expression" | "self" => found.push(view.text(node)),
        "identifier" => {
            found.push(view.text(node));
            let held = bindings
                .filter(|_| steps > 0)
                .and_then(|bindings| bindings.resolve(node));
            let value = held.filter(|held| view.kind(held.holder) == "let_declaration");
            if let Some(value) = value.and_then(|held| view.field(held.holder, "value")) {
                paths(view, bindings, value, steps - 1, found);
            }
        }
        "call_expression" => {
            for part in receiver(view, node).into_iter().chain(arguments(view, node)) {
                paths(view, bindings, part, steps, found);
            }
        }
        _ => {
            for child in view.children(node) {
                paths(view, bindings, *child, steps, found);
            }
        }
    }
}
