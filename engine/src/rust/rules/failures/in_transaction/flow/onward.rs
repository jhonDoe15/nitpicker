use super::super::scope::File;
use super::super::scope::Scope;
use super::walk::{EXITS, STOPS, target};
use crate::rust::rules::support::{LOOPS, callee};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Again(u32),
    Out(u32),
    Gone,
}

pub struct Onward<'a, 'f> {
    pub file: &'a File<'f>,
    pub scope: &'a Scope,
    pub commits: &'a [u32],
}

impl Onward<'_, '_> {
    fn every(&self, branches: &[Option<u32>]) -> Option<Way> {
        let ways: Option<Vec<Way>> = branches
            .iter()
            .map(|branch| branch.and_then(|branch| self.way(branch)))
            .collect();
        ways?.into_iter().min_by_key(|way| match way {
            Way::Again(_) => 0,
            Way::Out(_) => 1,
            Way::Gone => 2,
        })
    }

    fn choice(&self, node: u32) -> Option<Way> {
        let view = &self.file.view;
        if view.kind(node) == "if_expression" {
            return self.every(&[view.field(node, "consequence"), view.field(node, "alternative")]);
        }
        let arms = view
            .children(view.field(node, "body")?)
            .iter()
            .filter(|arm| view.kind(**arm) == "match_arm");
        self.every(&arms.map(|arm| view.field(*arm, "value")).collect::<Vec<Option<u32>>>())
    }

    fn first(&self, nodes: &[u32]) -> Option<Way> {
        nodes.iter().find_map(|node| self.way(*node))
    }

    fn way(&self, node: u32) -> Option<Way> {
        let view = &self.file.view;
        let inner = || self.first(view.children(node));
        match view.kind(node) {
            "closure_expression" | "async_block" | "function_item" | "const_block" => None,
            "return_expression" => Some(Way::Gone),
            "break_expression" => target(view, node).map(Way::Out),
            "continue_expression" => target(view, node).map(Way::Again),
            "if_expression" => view
                .field(node, "condition")
                .and_then(|head| self.way(head))
                .or_else(|| self.choice(node)),
            "match_expression" => view
                .field(node, "value")
                .and_then(|head| self.way(head))
                .or_else(|| self.choice(node)),
            "let_declaration" => view.field(node, "value").and_then(|value| self.way(value)),
            "binary_expression" => view.field(node, "left").and_then(|left| self.way(left)),
            kind if LOOPS.contains(&kind) => None,
            "macro_invocation" => {
                let name = view.field(node, "macro").map_or("", |name| view.text(name));
                STOPS
                    .contains(&name.rsplit("::").next().unwrap_or(name))
                    .then_some(Way::Gone)
            }
            "call_expression" => inner().or_else(|| {
                let ends = callee(view, node).is_some_and(|name| EXITS.contains(&name));
                (ends || self.commits.contains(&node)).then_some(Way::Gone)
            }),
            _ => inner(),
        }
    }

    fn after(&self, at: u32, outer: u32, taken: &[Option<u32>]) -> Option<Way> {
        let view = &self.file.view;
        match view.kind(outer) {
            "if_expression" | "match_expression"
                if self.file.is_field(at, "condition") || self.file.is_field(at, "value") =>
            {
                if taken.is_empty() {
                    self.choice(outer)
                } else {
                    self.every(taken)
                }
            }
            "return_expression" => Some(Way::Gone),
            "break_expression" => target(view, outer).map(Way::Out),
            "block" => {
                let siblings = view.children(outer);
                let next = siblings
                    .iter()
                    .position(|sibling| *sibling == at)
                    .map_or(siblings.len(), |place| place + 1);
                self.first(&siblings[next..])
            }
            "call_expression" if self.commits.contains(&outer) => Some(Way::Gone),
            _ => None,
        }
    }

    fn is_a_choice_between(&self, outer: u32, at: u32, later: u32) -> bool {
        let view = &self.file.view;
        let is_head = |node: u32| {
            view.field(outer, "condition")
                .is_some_and(|head| self.file.covers(head, node))
        };
        matches!(view.kind(outer), "if_expression" | "match_block") && !is_head(at) && !is_head(later)
    }

    pub fn comes_to(&self, from: u32, later: u32, taken: impl Fn(u32) -> Vec<Option<u32>>) -> bool {
        let view = &self.file.view;
        let stays_in = |around: u32| !self.file.covers(around, self.scope.end);
        let mut is_ahead = self.file.start(from) < self.file.start(later);
        let mut at = from;
        while at != self.scope.end {
            let Some(outer) = view.parent(at) else { return false };
            let holds_both = self.file.covers(outer, later);
            let is_next_pass = LOOPS.contains(&view.kind(outer)) && self.file.is_field(at, "body");
            is_ahead &= !(holds_both && self.is_a_choice_between(outer, at, later));
            if holds_both && (is_next_pass || is_ahead) {
                return true;
            }
            match self.after(at, outer, &taken(outer)) {
                None => at = outer,
                Some(Way::Again(around)) if stays_in(around) => {
                    if self.file.covers(around, later) {
                        return true;
                    }
                    at = around;
                }
                Some(Way::Out(around)) if stays_in(around) => {
                    is_ahead &= !self.file.covers(around, later);
                    at = around;
                }
                Some(_) => return false,
            }
        }
        false
    }
}
