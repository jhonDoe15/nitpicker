//! `Promise.race` with a timer among the promises.
use super::{State, Wait};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

impl<'w> World<'w> {
    pub fn race(&self, at: At<'w>) -> Option<Wait<'w>> {
        let AstKind::CallExpression(it) = at.kind() else {
            return None;
        };
        if !it.callee.is_specific_member_access("Promise", "race") {
            return None;
        }
        let arms = self.arms(at.argument(0)?)?;
        let (mut works, mut timers) = (Vec::new(), Vec::new());
        for arm in arms {
            match self.timer(arm) {
                Some(timer) => timers.push(timer),
                None => works.extend(self.work(arm)),
            }
        }
        let first = timers.first()?;
        let (state, limit) = (first.state, first.limit);
        let state = if timers.iter().any(|timer| timer.state != state) {
            State::Throws
        } else {
            state
        };
        let regions = timers.into_iter().flat_map(|timer| timer.regions).collect();
        (!works.is_empty()).then_some(Wait {
            at,
            works,
            limit,
            state,
            regions,
            is_repeated: false,
        })
    }

    fn arms(&self, list: At<'w>) -> Option<Vec<At<'w>>> {
        let Value::Code(list) = self.value(list) else {
            return None;
        };
        let AstKind::ArrayExpression(it) = list.kind() else {
            return None;
        };
        Some(
            it.elements
                .iter()
                .filter_map(|element| element.as_expression())
                .map(|arm| list.to(arm).bare())
                .collect(),
        )
    }
}
