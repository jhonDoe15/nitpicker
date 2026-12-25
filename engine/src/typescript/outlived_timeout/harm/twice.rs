//! Work that is done a second time while the first is still running.
use super::{Case, Found, Harm};
use crate::typescript::outlived_timeout::known::acts::{Kind, Power};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::work::deeds::Deed;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

impl<'w> Case<'_, 'w> {
    pub fn twice(&self) -> Option<Found<'w>> {
        let has_pause = self.pauses();
        let adds = |deed: &&Deed<'w>| {
            deed.act.power == Power::Counter
                || deed.is_once()
                    && !super::late::is_noted(deed.call)
                    && !(has_pause && self.world.is_looked_up(deed.call))
        };
        let mut adding = self.deeds.iter().filter(adds);
        let found = match self.after.again {
            Some(_) => adding.next()?,
            None => adding.find(|deed| self.is_sent_elsewhere(deed))?,
        };
        if self.is_undone(found.site) {
            return None;
        }
        let harm = Harm::DoneTwice {
            has_fresh_key: found.act.power == Power::FreshKey,
        };
        Some(Found {
            harm,
            site: found.site,
            names: self.world.called(found.call),
        })
    }

    /// Whether the next try waits a while, so that it finds what the first one did in the meantime.
    fn pauses(&self) -> bool {
        static PAUSE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)setTimeout|sleep|delay|backoff|\bwait\(").expect("pattern"));
        let Some(around) = self.after.again else { return false };
        let around = match self.world.callee(around) {
            Callee::Own(helper) => helper,
            _ => around,
        };
        let waits = around
            .all()
            .filter(|at| matches!(at.kind(), AstKind::AwaitExpression(_)));
        let is_other =
            |at: &At<'w>| !at.holds(self.wait.at) && !at.text().contains("reject") && !at.text().contains("race(");
        waits
            .filter(is_other)
            .any(|at| PAUSE.is_match(at.text()) || self.world.timer(at.awaited()).is_some())
    }

    /// The code after the timeout sends the same through another provider.
    fn is_sent_elsewhere(&self, deed: &Deed<'w>) -> bool {
        if !matches!(deed.act.kind, Kind::Mail | Kind::Text | Kind::Money) {
            return false;
        }
        let given = |call: At<'w>| {
            call.arguments()
                .into_iter()
                .filter(|argument| argument.is_name())
                .filter_map(At::name)
        };
        let sent: Vec<_> = given(deed.call).collect();
        self.after.regions.iter().flat_map(|region| region.all()).any(|at| {
            matches!(at.kind(), AstKind::CallExpression(_))
                && self
                    .world
                    .act(at)
                    .is_some_and(|act| act.kind == deed.act.kind && act.power == Power::Once)
                && given(at).any(|name| sent.contains(&name))
        })
    }
}
