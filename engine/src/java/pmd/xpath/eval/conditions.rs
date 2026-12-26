//! Conditions: predicates and everything else that is only asked for a truth value.
use super::super::parse::{Axis, Expr, Test};
use super::super::quick::predicates::Predicates;
use super::super::value::{Env, Item};
use super::{Focus, Machine};

/// Whether an expression can only give nodes: a path that ends in a step.
pub fn nodes_only(expr: &Expr) -> bool {
    match expr {
        Expr::Step(..) => true,
        Expr::Path(_, right) => nodes_only(right),
        Expr::Filter(base, _) => nodes_only(base),
        _ => false,
    }
}

/// A function whose answer depends on no more of its argument than a condition does.
pub fn is_condition(name: &str, arguments: &[Expr]) -> bool {
    arguments.len() == 1 && matches!(name, "exists" | "empty" | "not" | "boolean")
}

/// Whether a predicate is a condition whatever it gives, never the number of a place.
fn conditional(predicate: &Expr) -> bool {
    match predicate {
        Expr::And(..) | Expr::Or(..) => true,
        Expr::Call(name, arguments) => is_condition(name.as_ref(), arguments),
        _ => nodes_only(predicate),
    }
}

impl Machine<'_, '_> {
    /// Whether an expression gives at least one item. Stops at the first one, as XPath processors do,
    /// so `exists(a//b[...])` does not visit every `b`.
    fn any(&self, expr: &Expr, focus: &Focus, env: &mut Env) -> bool {
        match expr {
            Expr::Step(axis, test, predicates) if let Some(item) = focus.item => {
                let in_turn = self.any_in_turn(item, *axis, test, predicates, env);
                in_turn.unwrap_or_else(|| self.any_reached(item, (*axis, test), predicates, env))
            }
            Expr::Path(left, right) => {
                let from = self.eval(left, focus, env);
                Focus::each(from.items()).any(|focus| self.any(right, &focus, env))
            }
            Expr::Filter(base, predicate) => {
                let from = self.eval(base, focus, env);
                self.any_kept(from.items(), predicate, env)
            }
            _ => !self.eval(expr, focus, env).is_empty(),
        }
    }

    fn any_reached(&self, from: &Item, (axis, test): (Axis, &Test), predicates: &Predicates, env: &mut Env) -> bool {
        let mut reached = Vec::new();
        self.reach(from, axis, test, &mut reached);
        let Some((last, earlier)) = predicates.split_last() else {
            return !reached.is_empty();
        };
        for predicate in earlier {
            reached = self.filter(reached, predicate, env);
        }
        self.any_kept(&reached, last, env)
    }

    fn any_kept(&self, candidates: &[Item], predicate: &Expr, env: &mut Env) -> bool {
        if let Expr::Whole(wanted) = predicate {
            return *wanted >= 1 && *wanted as usize <= candidates.len();
        }
        Focus::each(candidates).any(|focus| self.keeps(predicate, &focus, env))
    }

    /// Whether a predicate keeps the item in focus: a number names its position, anything else is a condition.
    fn keeps(&self, predicate: &Expr, focus: &Focus, env: &mut Env) -> bool {
        if conditional(predicate) {
            return self.test(predicate, focus, env);
        }
        let found = self.eval(predicate, focus, env);
        match found.items() {
            [Item::Whole(wanted)] => *wanted == focus.position as i64,
            [Item::Real(wanted)] => *wanted == focus.position as f64,
            _ => self.truth(&found),
        }
    }

    /// The boolean value of an expression, looking no further than needed.
    pub fn test(&self, expr: &Expr, focus: &Focus, env: &mut Env) -> bool {
        match expr {
            Expr::And(left, right) => self.test(left, focus, env) && self.test(right, focus, env),
            Expr::Or(left, right) => self.test(left, focus, env) || self.test(right, focus, env),
            Expr::Call(name, arguments) if is_condition(name.as_ref(), arguments) => match name.as_ref() {
                "exists" => self.any(&arguments[0], focus, env),
                "empty" => !self.any(&arguments[0], focus, env),
                "not" => !self.test(&arguments[0], focus, env),
                _ => self.test(&arguments[0], focus, env),
            },
            Expr::General(cmp, left, right) => self.general(*cmp, left, right, focus, env),
            _ if nodes_only(expr) => self.any(expr, focus, env),
            _ => self.truth(&self.eval(expr, focus, env)),
        }
    }

    pub fn filter(&self, mut candidates: Vec<Item>, predicate: &Expr, env: &mut Env) -> Vec<Item> {
        if let Expr::Whole(wanted) = predicate {
            let at = *wanted as usize;
            if at >= 1 && at <= candidates.len() {
                candidates.swap(0, at - 1);
                candidates.truncate(1);
            } else {
                candidates.clear();
            }
            return candidates;
        }
        // Kept candidates move to the front; the ones still to be asked stay where they are.
        let size = candidates.len();
        let mut kept = 0;
        for index in 0..size {
            let focus = Focus {
                item: Some(&candidates[index]),
                position: index + 1,
                size,
            };
            if self.keeps(predicate, &focus, env) {
                candidates.swap(kept, index);
                kept += 1;
            }
        }
        candidates.truncate(kept);
        candidates
    }
}
