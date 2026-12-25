use super::state::{Event, State};
use super::values::patterns::{fits, given};
use super::values::{Fits, OTHER, Value, What};
use super::{Walk, methods};
use crate::rust::rules::failures::as_empty::calls::fate::{Fate, is_tail, macro_name};
use crate::wording::verbs::Act;

impl Walk<'_, '_> {
    pub fn answer(&mut self, node: u32) {
        if self.state.is_over {
            return;
        }
        match self.view.kind(node) {
            "block" => {
                let depth = self.state.depth();
                let children = self.view.children(node).to_vec();
                let last = children.last().copied().filter(|last| is_tail(self.view, *last));
                children.iter().filter(|child| Some(**child) != last).for_each(|child| {
                    self.eval(*child);
                });
                match last {
                    Some(last) => self.answer(last),
                    None if !self.state.is_over => self.ends(None, OTHER),
                    None => {}
                }
                self.state.leave(depth);
            }
            "expression_statement" | "else_clause" | "unsafe_block" if !self.view.children(node).is_empty() => {
                self.answer(self.view.children(node)[0]);
            }
            "if_expression" | "match_expression" if self.is_split(node) => {
                self.branch(node, true);
            }
            _ => {
                let value = self.eval(node);
                if !self.state.is_over {
                    self.ends(Some(node), value);
                }
            }
        }
    }

    fn is_split(&self, node: u32) -> bool {
        self.state.is_hit || self.contains_site(node)
    }

    pub fn branch(&mut self, node: u32, is_answer: bool) -> Value {
        if self.view.kind(node) == "if_expression" { self.of_if(node, is_answer) } else { self.of_match(node, is_answer) }
    }

    pub fn always_exits(&self, branch: u32) -> bool {
        let view = self.view;
        match view.kind(branch) {
            "block" => view.children(branch).iter().any(|child| self.always_exits(*child)),
            "expression_statement" | "else_clause" | "unsafe_block" => {
                view.children(branch).last().is_some_and(|inner| self.always_exits(*inner))
            }
            "return_expression" | "break_expression" | "continue_expression" => true,
            "macro_invocation" => methods::ENDS.contains(&macro_name(view, branch)),
            "if_expression" => {
                let sides = ["consequence", "alternative"].map(|side| view.field(branch, side));
                sides.into_iter().all(|side| side.is_some_and(|side| self.always_exits(side)))
            }
            "match_expression" => {
                let arms = view.field(branch, "body").map(|body| view.children(body)).unwrap_or_default();
                let values = arms.iter().map(|arm| view.field(*arm, "value"));
                values.into_iter().all(|value| value.is_some_and(|value| self.always_exits(value)))
            }
            _ => false,
        }
    }

    pub fn skips(&mut self, region: u32) {
        for name in self.changed_in(region) {
            let held = self.state.get(&name);
            if held.what != What::Other {
                self.state.set(&name, Value::due(held.what));
            }
        }
        if self.always_exits(region) {
            return;
        }
        for (node, called) in self.calls.inside(region) {
            let is_removal = called.act == Some(Act::Remove) && called.changes_a_store();
            if is_removal && super::super::calls::fate::fate(self.view, node) == Fate::Passed {
                self.state.events.push(Event::Skipped { start: self.start_of(node), called });
            }
        }
    }

    fn side(&mut self, side: Option<u32>, because: Option<u32>, is_answer: bool) -> Value {
        let before = std::mem::replace(&mut self.state.because, because);
        let value = match side {
            Some(side) if is_answer => {
                self.answer(side);
                OTHER
            }
            Some(side) => self.eval(side),
            None => {
                if is_answer {
                    self.ends(None, OTHER);
                }
                OTHER
            }
        };
        let is_due = because != before && because.is_some();
        self.state.because = before;
        Value { due: value.due || is_due && value.what != What::Other, ..value }
    }

    fn fork(&mut self, sides: Vec<(Option<u32>, Option<u32>, Vec<(String, Value)>)>, is_answer: bool) -> Value {
        let start = self.state.clone();
        let mut found: Option<(State, Value)> = None;
        for (side, because, names) in sides {
            self.state = start.clone();
            let depth = self.state.depth();
            names.into_iter().for_each(|(name, value)| self.state.bind(name, value));
            let value = self.side(side, because, is_answer);
            self.state.leave(depth);
            let state = std::mem::take(&mut self.state);
            found = Some(match found {
                None => (state, value),
                Some((held, known)) => {
                    let value = match (held.is_over, state.is_over) {
                        (true, _) => value,
                        (_, true) => known,
                        _ if held.is_hit != state.is_hit => if held.is_hit { known } else { value },
                        _ => known.merged(value),
                    };
                    (held.joined(state), value)
                }
            });
        }
        let (state, value) = found.unwrap_or((start, OTHER));
        self.state = state;
        value
    }

    pub fn decide(&mut self, condition: u32) -> Value {
        let view = self.view;
        match view.kind(condition) {
            "let_condition" => {
                let Some((pattern, value)) = view.field(condition, "pattern").zip(view.field(condition, "value")) else {
                    return OTHER;
                };
                let value = self.eval(value);
                if value.is(What::Reason) || value.is(What::Raised) {
                    self.keeps();
                    return OTHER;
                }
                let found = fits(view, pattern, value);
                if value.is(What::Failed) {
                    self.drops(pattern, true);
                }
                given(view, pattern, value).into_iter().for_each(|(name, value)| self.state.bind(name, value));
                match found {
                    _ if !value.due => OTHER,
                    Fits::Yes => Value::due(What::Full),
                    Fits::No => Value::due(What::Empty),
                    Fits::Maybe => OTHER,
                }
            }
            "let_chain" => {
                let parts = view.children(condition).to_vec();
                let values: Vec<Value> = parts.into_iter().map(|part| self.decide(part)).collect();
                values.into_iter().reduce(Value::both).unwrap_or(OTHER)
            }
            _ => self.eval(condition),
        }
    }

    fn of_if(&mut self, node: u32, is_answer: bool) -> Value {
        let view = self.view;
        let depth = self.state.depth();
        let found = view.field(node, "condition").map_or(OTHER, |condition| self.decide(condition));
        if self.state.is_over {
            return OTHER;
        }
        let (consequence, alternative) = (view.field(node, "consequence"), view.field(node, "alternative"));
        let because = self.state.because;
        let decided = match found.what {
            What::Full if found.due => Some((consequence, alternative)),
            What::Empty if found.due => Some((alternative, consequence)),
            _ => None,
        };
        let value = match decided {
            Some((taken, left)) => {
                if let Some(left) = left {
                    self.skips(left);
                }
                let value = self.side(taken, Some(node), is_answer);
                if left.is_some_and(|left| self.always_exits(left)) {
                    self.state.because = Some(node);
                }
                value
            }
            None => {
                let first = if found.is(What::Unsure) { Some(node) } else { because };
                self.fork(vec![(consequence, first, Vec::new()), (alternative, because, Vec::new())], is_answer)
            }
        };
        self.state.leave(depth);
        value
    }

    fn of_match(&mut self, node: u32, is_answer: bool) -> Value {
        let view = self.view;
        let value = view.field(node, "value").map_or(OTHER, |value| self.eval(value));
        if self.state.is_over {
            return OTHER;
        }
        if value.is(What::Reason) || value.is(What::Raised) {
            self.keeps();
            return OTHER;
        }
        let arms = view.field(node, "body").map(|body| view.children(body).to_vec()).unwrap_or_default();
        let (mut sides, mut left, mut is_settled) = (Vec::new(), Vec::new(), false);
        for arm in arms {
            let Some(pattern) = view.field(arm, "pattern") else { continue };
            let names = given(view, pattern, value);
            let is_asked = view.field(pattern, "condition").is_some_and(|guard| {
                let reason = |(name, held): &(String, Value)| {
                    matches!(held.what, What::Reason | What::Failed)
                        && crate::rust::rules::support::reads(view, guard, name)
                };
                names.iter().any(reason)
            });
            if is_asked && value.due {
                self.keeps();
                return OTHER;
            }
            let found = if is_settled { Fits::No } else { fits(view, pattern, value) };
            if found == Fits::No {
                left.extend(view.field(arm, "value"));
                continue;
            }
            is_settled |= found == Fits::Yes && value.due;
            let text = view.text(pattern);
            if value.is(What::Failed) && (text.contains("Err") || text == "_") {
                self.drops(arm, true);
            }
            let because = if value.due { Some(node) } else { self.state.because };
            sides.push((view.field(arm, "value"), because, names));
        }
        if sides.is_empty() {
            self.state.is_over = true;
            return OTHER;
        }
        left.iter().for_each(|side| self.skips(*side));
        let answer = self.fork(sides, is_answer);
        if value.due && left.iter().any(|side| self.always_exits(*side)) {
            self.state.because = Some(node);
        }
        answer
    }
}
