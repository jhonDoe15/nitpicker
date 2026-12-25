//! The harm that work does after its timeout.
mod given_back;
mod late;
mod taken;
mod twice;

use super::after::After;
use super::known::acts::Power;
use super::known::callee::Callee;
use super::known::things::Lib;
use super::wait::{Wait, Work};
use super::work::deeds::Deed;
use super::world::World;
use super::world::at::At;
use late::{is_ensured, is_noted};
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    /// The connection goes back to its pool, or its transaction ends.
    ConnectionTaken,
    LockTaken,
    /// Whether it already has a key, which is new each time.
    DoneTwice {
        has_fresh_key: bool,
    },
    WritesLater,
    PoolConnectionLost {
        is_mysql: bool,
    },
    LockLost,
    ClientLost,
    /// The option of the package that takes a signal.
    GoesOnPaying {
        option: &'static str,
    },
}

#[derive(Debug)]
pub struct Found<'w> {
    pub harm: Harm,
    pub site: At<'w>,
    /// The call that does the harm, or what takes the connection away.
    pub names: String,
}

pub struct Case<'a, 'w> {
    pub world: &'a World<'w>,
    pub wait: &'a Wait<'w>,
    pub work: &'a Work<'w>,
    pub after: &'a After<'w>,
    pub deeds: Vec<Deed<'w>>,
}

impl<'w> World<'w> {
    /// The harm of each piece of work of a wait, one for each.
    pub fn harms(&self, wait: &Wait<'w>) -> Vec<Found<'w>> {
        let after = self.after(wait);
        if after.is_ended || is_shutting_down(wait.at) {
            return Vec::new();
        }
        let found = wait.works.iter().filter_map(|work| {
            if self.is_stopped(wait, work, &after.regions) {
                return None;
            }
            let deeds = self.deeds(work.body.unwrap_or(work.site));
            if deeds.looks_up {
                return None;
            }
            let own = deeds
                .list
                .iter()
                .map(|deed| Deed { site: if work.body.is_some() { deed.site } else { work.site }, ..*deed });
            let mut case = Case { world: self, wait, work, after: &after, deeds: own.collect() };
            case.drop_ended();
            if case.refuses_late() {
                case.deeds.retain(|deed| !matches!(deed.lib, Some(Lib::PrismaTx | Lib::KnexTx)));
            }
            if case.is_destroyed() {
                return None;
            }
            case.taken()
                .or_else(|| case.lost())
                .or_else(|| if case.is_lent_a_connection() { None } else { case.twice() })
                .or_else(|| {
                    if case.is_lent_a_connection() || case.is_said_to_go_on() {
                        None
                    } else {
                        case.later().or_else(|| case.paying())
                    }
                })
        });
        let found = found.collect();
        if self.is_spent() { Vec::new() } else { found }
    }
}

/// `gracefulShutdown`: the process ends soon, and nobody waits for a lock or a connection any more.
fn is_shutting_down(wait: At) -> bool {
    static ENDING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)shut_?down|tear_?down|(?:before|pre)_?exit|^onModuleDestroy$|^dispose$").expect("pattern")
    });
    wait.ancestors().filter_map(name_of).any(|name| ENDING.is_match(&name))
}

/// The name of a function, or of what holds it.
fn name_of(function: At) -> Option<String> {
    match function.kind() {
        AstKind::Function(it) => it.id.as_ref().map(|id| id.name.to_string()).or_else(|| key_of(function.up())),
        AstKind::ArrowFunctionExpression(_) => key_of(function.up()),
        _ => None,
    }
}

fn key_of(holder: At) -> Option<String> {
    match holder.kind() {
        AstKind::MethodDefinition(it) => it.key.static_name().map(|key| key.display().to_string()),
        AstKind::PropertyDefinition(it) => it.key.static_name().map(|key| key.display().to_string()),
        AstKind::ObjectProperty(it) => it.key.static_name().map(|key| key.display().to_string()),
        AstKind::VariableDeclarator(it) => it.id.get_binding_identifier().map(|id| id.name.to_string()),
        _ => None,
    }
}

impl<'w> Case<'_, 'w> {
    pub fn limit(&self) -> Option<f64> {
        self.wait.limit.and_then(|limit| self.world.number(limit))
    }

    /// Leaves out what a transaction does that ends before the wait, or whose own limit is not shown.
    fn drop_ended(&mut self) {
        let limit = self.limit();
        self.deeds.retain(|deed| match (deed.ends_after, limit) {
            (None, _) => true,
            (Some(own), Some(limit)) => own > limit,
            (Some(_), None) => false,
        });
    }

    /// Prisma and Knex refuse the queries of a transaction that has ended.
    fn refuses_late(&self) -> bool {
        self.after.lent.iter().any(|lent| match self.world.callee(lent.call) {
            Callee::Method { thing, names } => {
                matches!(thing.lib, Lib::Prisma | Lib::Knex | Lib::KnexTx)
                    && matches!(names.as_slice(), ["$transaction" | "transaction"])
            }
            _ => false,
        })
    }

    /// `runner.run((manager) => ..)`: the helper that waits takes the connection back, and is judged itself.
    fn is_lent_a_connection(&self) -> bool {
        let is_given = self.wait.at.arguments().into_iter().any(|given| {
            let is_work = given.holds(self.work.site) || self.work.body == Some(given);
            is_work && given.is_function() && !given.parameters().is_empty()
        });
        let Callee::Own(helper) = self.world.callee(self.wait.at) else { return false };
        is_given
            && helper.all().any(|at| {
                matches!(at.kind(), AstKind::CallExpression(_))
                    && matches!(at.called(), "release" | "rollbackTransaction")
            })
    }

    /// The work adds something once the caller has been told that it failed. Late writes that end the same however
    /// often they run are right in the end.
    fn later(&self) -> Option<Found<'w>> {
        if !self.after.is_told {
            return None;
        }
        let late: Vec<&Deed<'w>> = self
            .deeds
            .iter()
            .filter(|deed| deed.is_late && deed.is_write() && !is_noted(deed.call) && !is_ensured(deed))
            .collect();
        let is_new = |deed: &&Deed<'w>| deed.is_new() && !self.world.is_looked_up(deed.call);
        let first = late.iter().any(is_new).then(|| late.first())??;
        Some(Found { harm: Harm::WritesLater, site: first.site, names: self.world.called(first.call) })
    }

    /// `'We go on in the background'`: a text next to the wait says that the work goes on.
    fn is_said_to_go_on(&self) -> bool {
        static GOES_ON: LazyLock<Regex> = LazyLock::new(|| {
            let still = r"\bstill (?:running|working|being)|\b(?:continues|keeps) (?:to run|running|working)";
            Regex::new(&format!("(?i)in the background|{still}")).expect("pattern")
        });
        let around = self.wait.at.function().into_iter().flat_map(At::all);
        let mut said = self.after.regions.iter().flat_map(|region| region.all()).chain(around).filter(|at| {
            matches!(at.kind(), AstKind::StringLiteral(_) | AstKind::TemplateLiteral(_)) && !self.wait.at.holds(*at)
        });
        said.any(|text| GOES_ON.is_match(text.text()))
    }

    /// Many answers of a model, one after the other.
    fn paying(&self) -> Option<Found<'w>> {
        let has_own_limit = |deed: &Deed<'w>| {
            deed.call != self.work.site
                && deed.call.arguments().into_iter().any(|given| !self.world.signals_in(given).is_empty())
        };
        let found = self
            .deeds
            .iter()
            .filter(|deed| !has_own_limit(deed))
            .find(|deed| deed.act.power == Power::ModelSteps || deed.act.power == Power::Model && deed.is_looped)?;
        let is_stored = self.deeds.iter().skip_while(|deed| deed.call != found.call).any(Deed::is_write);
        if is_stored {
            return None;
        }
        let has_signal = matches!(found.lib, Some(Lib::OpenAi | Lib::Anthropic)) || found.call.called() == "run";
        let option = if has_signal { "signal" } else { "abortSignal" };
        Some(Found { harm: Harm::GoesOnPaying { option }, site: found.site, names: self.world.called(found.call) })
    }
}
