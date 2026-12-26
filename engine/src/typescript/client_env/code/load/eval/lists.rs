//! Lists of names that the code walks: `required.filter((name) => !process.env[name])`.
use super::super::super::super::apps::names::Source;
use super::super::values::{Cause, Evaluated, State, Val};
use super::Eval;
use oxc_ast::ast::{ArrayExpression, Expression};
use oxc_span::GetSpan;

impl<'b> Eval<'_, 'b> {
    pub(super) fn list(&mut self, list: &'b ArrayExpression<'b>) -> Evaluated {
        let mut values = Vec::new();
        for each in &list.elements {
            values.push(match each.as_expression() {
                Some(expression) => Some(self.value(expression)?),
                None => None,
            });
        }
        let all: Option<Vec<Val>> = values.into_iter().collect();
        Ok(all.map_or_else(Val::unknown, |values| Val::of(State::List(values))))
    }

    /// What a function that is handed over gives for these arguments.
    fn answered(&mut self, function: &'b Expression<'b>, given: &[Val]) -> Evaluated {
        match function.get_inner_expression() {
            Expression::Identifier(name) => match self.module.symbol(name) {
                Some(symbol) => self.followed(symbol, given),
                None if name.name == "Boolean" => Ok(as_boolean(given.first())),
                None => Ok(Val::unknown()),
            },
            inline @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => {
                self.inline(inline, given)
            }
            _ => Ok(Val::unknown()),
        }
    }

    /// `list.forEach(...)` and the like, when the result is certain for every entry.
    pub(in super::super) fn walked(
        &mut self,
        entries: &[Val],
        method: &str,
        function: Option<&'b Expression<'b>>,
    ) -> Evaluated {
        let Some(function) = function.filter(|_| matches!(method, "forEach" | "map" | "filter" | "some" | "every"))
        else {
            return Ok(Val::unknown());
        };
        let mut answers = Vec::new();
        for (at, entry) in entries.iter().enumerate() {
            answers.push(self.answered(function, &[entry.clone(), Val::of(State::Number(at))])?);
        }
        if method == "map" {
            return Ok(Val::of(State::List(answers)));
        }
        let Some(truths) = answers.iter().map(Val::truth).collect::<Option<Vec<bool>>>() else {
            return Ok(Val::unknown());
        };
        let of = |wanted: bool| {
            let matching = answers.iter().zip(&truths).filter(move |(_, truth)| **truth == wanted);
            matching
                .flat_map(|(answer, _)| answer.causes.clone())
                .collect::<Vec<_>>()
        };
        Ok(match method {
            "filter" => {
                let kept = entries
                    .iter()
                    .zip(&truths)
                    .filter(|(_, truth)| **truth)
                    .map(|(entry, _)| entry.clone());
                Val::of(State::List(kept.collect())).because(&of(true))
            }
            "some" => Val::truthy(truths.contains(&true)).because(&of(truths.contains(&true))),
            "every" => Val::truthy(!truths.contains(&false)).because(&of(!truths.contains(&false))),
            _ => Val::unknown(),
        })
    }

    /// The call is handed the name itself, alone or in a list.
    pub(in super::super) fn names(given: &[Val], name: &str) -> bool {
        given.iter().any(|each| match &each.state {
            State::Text(text) => text == name,
            State::List(entries) => Self::names(entries, name),
            _ => false,
        })
    }

    /// `missing.push(name)`: from here on the list surely has entries, for want of what led here. What other code adds
    /// or not makes no difference to that.
    pub(in super::super) fn grow(&mut self, list: &Expression<'b>) {
        let Expression::Identifier(name) = list.get_inner_expression() else {
            return;
        };
        let Some(known) = self.module.symbol(name).and_then(|symbol| self.grown.get_mut(&symbol)) else {
            return;
        };
        let is_filled_anyway = known.state == State::Growing(true) && known.causes.is_empty();
        if self.conditions.is_empty() {
            known.causes.clear();
        } else if !is_filled_anyway {
            known.causes.extend(self.conditions.iter().cloned());
        }
        known.state = State::Growing(true);
    }

    pub(in super::super) fn cause(&self, name: &str, source: Source, at: &impl GetSpan) -> Cause {
        let file = self.module.parsed.path.to_string();
        Cause {
            name: name.to_string(),
            file,
            place: self.module.parsed.place(at.span()),
            source,
        }
    }
}

pub(in super::super) fn as_boolean(given: Option<&Val>) -> Val {
    match given.map(|value| (value.truth(), &value.causes)) {
        Some((Some(truth), causes)) => Val::truthy(truth).because(causes),
        Some((None, _)) => Val::unknown(),
        None => Val::truthy(false),
    }
}
