//! A promise written by hand that settles with the work or when the time is over.
use super::timer::Settlers;
use super::{Wait, root};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;

impl<'w> World<'w> {
    pub fn written_wait(&self, at: At<'w>) -> Option<Wait<'w>> {
        let settlers = Settlers::of(at)?;
        let timers = settlers.timers();
        let first = timers.first()?;
        let is_waited = |call: &At<'w>| {
            matches!(call.kind(), AstKind::CallExpression(_))
                && call.called() == "then"
                && call
                    .callee()
                    .and_then(At::member)
                    .is_some_and(|(object, _)| root(object).0 == object)
                && call
                    .arguments()
                    .iter()
                    .any(|argument| settlers.settles(*argument).is_some())
        };
        let is_delayed = |at: At<'w>| {
            timers
                .iter()
                .flat_map(|timer| &timer.regions)
                .any(|region| region.holds(at))
        };
        let chains: Vec<At<'w>> = settlers
            .executor
            .all()
            .filter(is_waited)
            .filter(|chain| !is_delayed(*chain))
            .collect();
        let sets: Vec<Name<'w>> = timers
            .iter()
            .flat_map(|timer| &timer.regions)
            .flat_map(|region| set_in(*region))
            .collect();
        if chains.iter().any(|chain| takes_late(*chain, &sets, settlers.resolve)) {
            return None;
        }
        let works: Vec<_> = chains
            .into_iter()
            .filter_map(|chain| self.work(chain.callee()?.member()?.0))
            .chain(self.awaited_inside(&settlers))
            .collect();
        let (limit, state) = (first.limit, first.state);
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

    /// `resolve(await work())` in a function that the executor runs.
    fn awaited_inside(&self, settlers: &Settlers<'w>) -> Vec<super::Work<'w>> {
        let calls = settlers.executor.all().filter(|at| {
            at.callee()
                .and_then(At::name)
                .is_some_and(|name| Some(name) == settlers.resolve)
        });
        let given = calls.filter_map(|call| match call.argument(0)?.kind() {
            AstKind::AwaitExpression(it) => self.work(call.to(&it.argument)),
            _ => None,
        });
        given.collect()
    }
}

/// The variables that a piece of code sets: `late = true`.
fn set_in(region: At) -> Vec<Name> {
    let set = region.all().filter_map(|at| match at.kind() {
        AstKind::AssignmentExpression(it) => at.to(&it.left).name(),
        _ => None,
    });
    set.collect()
}

/// `(value) => { if (!late) return resolve(value); close(value); }`: what comes late is not lost.
fn takes_late<'w>(chain: At<'w>, sets: &[Name<'w>], resolve: Option<Name<'w>>) -> bool {
    let Some(handler) = chain.argument(0).filter(|handler| handler.is_function()) else {
        return false;
    };
    let Some(given) = handler.parameters().first().and_then(|given| given.bound()) else {
        return false;
    };
    let asks = handler.all().any(|at| match at.kind() {
        AstKind::IfStatement(it) => {
            let only_leaves = at.to(&it.consequent).text().trim_matches(['{', '}', ';', ' ', '\n']) == "return";
            !only_leaves && at.to(&it.test).names().iter().any(|name| sets.contains(name))
        }
        _ => false,
    });
    let uses = |at: At<'w>| {
        matches!(at.kind(), AstKind::CallExpression(_))
            && at
                .callee()
                .is_some_and(|callee| resolve.is_none() || callee.name() != resolve)
            && at.reads(given)
    };
    asks && handler.all().any(uses)
}
