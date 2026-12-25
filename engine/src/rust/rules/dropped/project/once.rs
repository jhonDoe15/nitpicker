//! Whether the only way a function of the project can fail is that the value it sets was set before.
use crate::rust::rules::support::{View, callee, receiver};

const HANDING: &[&str] = &[
    "map",
    "map_err",
    "inspect_err",
    "context",
    "with_context",
    "is_err",
    "is_ok",
];

fn initialises(view: &View, node: u32) -> bool {
    view.kind(node) == "call_expression" && callee(view, node) == Some("get_or_init")
}

/// Whether a node is `STATIC.set(..)`, also handed on.
fn sets(view: &View, node: u32) -> bool {
    if view.kind(node) != "call_expression" {
        return false;
    }
    let (Some(name), Some(cell)) = (callee(view, node), receiver(view, node)) else {
        return false;
    };
    let constant = || {
        view.text(cell)
            .chars()
            .all(|letter| letter.is_uppercase() || letter == '_')
    };
    (name == "set" && constant()) || (HANDING.contains(&name) && sets(view, cell))
}

/// The names that tell whether the value was set before: what `get_or_init` gave, and the flags its closure sets.
struct Witnesses<'f> {
    kept: Vec<&'f str>,
    flags: Vec<&'f str>,
}

impl<'f> Witnesses<'f> {
    fn of(view: &View<'f>, body: u32) -> Witnesses<'f> {
        let kept = view
            .below(body)
            .filter(|node| view.kind(*node) == "let_declaration")
            .filter(|node| view.below(*node).any(|below| initialises(view, below)))
            .filter_map(|node| view.field(node, "pattern"))
            .map(|pattern| view.text(pattern))
            .collect();
        let flags = view
            .below(body)
            .filter(|node| initialises(view, *node))
            .flat_map(|node| view.below(node))
            .filter(|node| view.kind(*node) == "assignment_expression")
            .filter_map(|node| view.field(node, "left"))
            .map(|left| view.text(left))
            .collect();
        Witnesses { kept, flags }
    }

    /// Whether a condition asks if the value was set before.
    fn asked(&self, view: &View, condition: u32) -> bool {
        let text = view.text(condition);
        let compares = text.contains("==") || text.contains("!=") || text.contains("ptr::eq");
        let mentions = |node: u32| {
            initialises(view, node) || (view.kind(node) == "identifier" && self.kept.contains(&view.text(node)))
        };
        sets(view, condition)
            || self.flags.contains(&text.trim_start_matches('!'))
            || (compares && view.below(condition).any(mentions))
    }

    fn behind_the_question(&self, view: &View, node: u32) -> bool {
        let mut at = view.parent(node);
        while let Some(holder) = at {
            let asked = match view.kind(holder) {
                "if_expression" => view.field(holder, "condition"),
                "match_expression" => view.field(holder, "value"),
                _ => None,
            };
            if asked.is_some_and(|condition| self.asked(view, condition)) {
                return true;
            }
            at = view.parent(holder);
        }
        false
    }

    /// Whether a returned value fails, if at all, only because the value was set before.
    fn harmless(&self, view: &View, value: u32) -> bool {
        match view.kind(value) {
            "block" | "else_clause" | "return_expression" | "expression_statement" => view
                .children(value)
                .last()
                .is_some_and(|inner| self.harmless(view, *inner)),
            "match_expression" => view.field(value, "body").is_some_and(|body| {
                let mut arms = view.children(body).iter().filter_map(|arm| view.field(*arm, "value"));
                arms.all(|arm| self.harmless(view, arm))
            }),
            "if_expression" => ["consequence", "alternative"]
                .iter()
                .all(|side| view.field(value, side).is_none_or(|taken| self.harmless(view, taken))),
            _ => {
                let text = view.text(value);
                text.starts_with("Ok(")
                    || sets(view, value)
                    || (text.starts_with("Err(") && self.behind_the_question(view, value))
            }
        }
    }
}

/// Whether the function sets a value once and no other failure comes out of it.
pub fn sets_once(view: &View, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    if !view.below(body).any(|node| initialises(view, node) || sets(view, node)) {
        return false;
    }
    let witnesses = Witnesses::of(view, body);
    view.below(body).all(|node| match view.kind(node) {
        "try_expression" => view.children(node).first().is_some_and(|inner| sets(view, *inner)),
        "return_expression" => witnesses.harmless(view, node),
        _ => true,
    }) && witnesses.harmless(view, body)
}
