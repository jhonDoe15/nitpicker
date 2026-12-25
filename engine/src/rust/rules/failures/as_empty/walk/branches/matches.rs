use crate::rust::rules::failures::as_empty::walk::Walk;
use crate::rust::rules::failures::as_empty::walk::values::patterns::{
    excludes, fits, given, is_of_an_option, names_one_failure,
};
use crate::rust::rules::failures::as_empty::walk::values::{Fits, OTHER, Value, What};

impl Walk<'_, '_> {
    fn tells_failures_apart(&self, arms: &[u32]) -> bool {
        let view = self.view;
        let answer = |arm: &u32| {
            let value = view.field(*arm, "value")?;
            let inner = std::iter::successors(Some(value), |at| match view.kind(*at) {
                "block" | "expression_statement" | "return_expression" => view.children(*at).last().copied(),
                _ => None,
            });
            inner.last().map(|answer| view.text(answer))
        };
        let pattern = |arm: &u32| view.field(*arm, "pattern");
        if arms.iter().filter_map(pattern).any(|one| is_of_an_option(view, one)) {
            return true;
        }
        let of_one = |arm: &&u32| pattern(arm).is_some_and(|pattern| names_one_failure(view, pattern));
        let (named, others): (Vec<&u32>, Vec<&u32>) = arms.iter().partition(of_one);
        let of_any = others.into_iter().rfind(|arm| {
            pattern(arm).is_some_and(|pattern| fits(view, pattern, Value::due(What::Failed)) == Fits::Yes)
        });
        of_any.is_some_and(|any| named.into_iter().any(|one| answer(one) != answer(any)))
    }

    fn of_tuple(&mut self, node: u32, tuple: u32, is_answer: bool) -> Value {
        let view = self.view;
        let parts = self.each(tuple);
        if parts
            .iter()
            .any(|part| matches!(part.what, What::Failed | What::Reason | What::Raised) && part.due)
        {
            self.keeps();
        }
        if self.state.is_over {
            return OTHER;
        }
        let arms = view
            .field(node, "body")
            .map(|body| view.children(body).to_vec())
            .unwrap_or_default();
        let (left, open): (Vec<u32>, Vec<u32>) = arms.into_iter().partition(|arm| {
            view.field(*arm, "pattern")
                .is_some_and(|pattern| excludes(view, pattern, &parts))
        });
        let because = if open.len() == 1 && !left.is_empty() {
            Some(node)
        } else {
            self.state.because
        };
        left.iter()
            .filter_map(|arm| view.field(*arm, "value"))
            .for_each(|side| self.skips(side));
        let of = |arm: u32| {
            let names = view
                .field(arm, "pattern")
                .map(|pattern| given(view, pattern, OTHER))
                .unwrap_or_default();
            (view.field(arm, "value"), because, names)
        };
        self.fork(open.into_iter().map(of).collect(), is_answer)
    }

    pub fn of_match(&mut self, node: u32, is_answer: bool) -> Value {
        let view = self.view;
        let asked = view.field(node, "value");
        if let Some(tuple) = asked.filter(|asked| view.kind(*asked) == "tuple_expression") {
            return self.of_tuple(node, tuple, is_answer);
        }
        let value = asked.map_or(OTHER, |value| self.eval(value));
        if self.state.is_over {
            return OTHER;
        }
        if value.is(What::Reason) || value.is(What::Raised) {
            self.keeps();
            return OTHER;
        }
        let arms = view
            .field(node, "body")
            .map(|body| view.children(body).to_vec())
            .unwrap_or_default();
        if value.is(What::Failed) && self.tells_failures_apart(&arms) {
            self.keeps();
            return OTHER;
        }
        let (mut sides, mut left, mut is_settled) = (Vec::new(), Vec::new(), false);
        for arm in arms {
            let Some(pattern) = view.field(arm, "pattern") else {
                continue;
            };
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
            let found = if is_settled {
                Fits::No
            } else {
                fits(view, pattern, value)
            };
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
