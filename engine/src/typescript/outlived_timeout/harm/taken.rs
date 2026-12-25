//! A connection, a transaction or a lock that ends while the work still uses it.
use super::{Case, Found, Harm};
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::wait::Wait;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

/// How a piece of code gives something back.
enum End<'w> {
    /// `client.release()`, a rollback, and what the message says to do instead.
    Connection(Name<'w>, String),
    /// Closed for good, which ends the work on it.
    Destroyed(Name<'w>),
    Lock,
}

const LEASED: [Lib; 3] = [Lib::PgConnection, Lib::MysqlConnection, Lib::TypeormRunner];

impl<'w> Case<'_, 'w> {
    pub fn taken(&self) -> Option<Found<'w>> {
        let ends = self.ends();
        let is_destroyed = |name: Name<'w>| ends.iter().any(|end| matches!(end, End::Destroyed(gone) if *gone == name));
        let connection = ends.iter().find_map(|end| match end {
            End::Connection(name, advice) if !is_destroyed(*name) => Some((self.use_of(*name)?, advice.clone())),
            _ => None,
        });
        let is_over = |site: At<'w>| self.database_stops(site) || self.server_stops(site) || self.is_waited_for(site);
        let connection = connection.filter(|(site, _)| !is_over(*site)).or_else(|| self.ended_transaction());
        if let Some((site, names)) = connection.filter(|(site, _)| !self.is_ping(*site)) {
            return Some(Found { harm: Harm::ConnectionTaken, site, names });
        }
        let is_locked = ends.iter().any(|end| matches!(end, End::Lock)) || self.runs_under_lock();
        let site = self.locked_write().filter(|_| is_locked)?;
        Some(Found { harm: Harm::LockTaken, site, names: String::new() })
    }

    /// `select 1` and `select version(), now()` ask nothing but whether the database is there.
    fn is_ping(&self, site: At<'w>) -> bool {
        let text = site.argument(0).and_then(|text| self.world.string(text));
        static ASKS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)^\s*select\s+(?:1|now\(\)|version\(\)|current_\w+(?:\(\))?|\s|,|as\s+\w+)+;?\s*$")
                .expect("pattern")
        });
        static CHECKS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)health|heartbeat|^ping|^probe|isalive|liveness|readiness").expect("pattern")
        });
        let is_check = || site.ancestors().filter_map(super::name_of).any(|name| CHECKS.is_match(&name));
        text.is_some_and(|text| {
            ASKS.is_match(&text) || text.trim_start().to_ascii_lowercase().starts_with("select") && is_check()
        })
    }

    /// `await client.query('rollback')`: a connection does one thing after the other, so this waits for the one query
    /// that the work is.
    fn is_waited_for(&self, site: At<'w>) -> bool {
        !self.later_on_same(site).is_empty()
    }

    /// The late row goes with the rollback that comes before the next try.
    pub fn is_undone(&self, site: At<'w>) -> bool {
        let Some(again) = self.after.again else { return false };
        let is_before = |call: At<'w>| {
            let is_later = again.function() == call.function() && again.span().start < call.span().start;
            again.holds(call) || !again.holds(site) && call.function() == site.function() && !is_later
        };
        self.later_on_same(site).into_iter().any(|call| self.is_rollback(call) && is_before(call))
    }

    fn is_rollback(&self, call: At<'w>) -> bool {
        let text = call.argument(0).and_then(|text| self.world.string(text));
        call.called().starts_with("rollback")
            || text.is_some_and(|text| text.trim().to_ascii_lowercase().starts_with("rollback"))
    }

    /// What the code after the timeout does on the same connection as the one query that the work is.
    fn later_on_same(&self, site: At<'w>) -> Vec<At<'w>> {
        let object = |call: At<'w>| call.callee().and_then(At::member).and_then(|(object, _)| object.name());
        let Some(name) = object(site).filter(|_| self.is_only_call(site)) else { return Vec::new() };
        let own = self.after.regions.iter().flat_map(|region| region.own());
        let waits = own.filter(|at| matches!(at.kind(), AstKind::AwaitExpression(_))).map(At::awaited);
        waits
            .filter(|call| {
                object(*call) == Some(name)
                    && matches!(call.called(), "query" | "execute" | "rollback" | "rollbackTransaction")
            })
            .collect()
    }

    fn is_only_call(&self, site: At<'w>) -> bool {
        let Some(body) = self.work.body else { return self.work.site == site };
        body.all().filter(|at| matches!(at.kind(), AstKind::CallExpression(_))).eq([site])
    }

    /// `set statement_timeout = 30000` on the same connection before.
    fn server_stops(&self, site: At<'w>) -> bool {
        let Some(function) = site.function() else { return false };
        function.own().filter(|at| at.span().end <= site.span().start).any(|at| {
            matches!(at.kind(), AstKind::CallExpression(_))
                && at.called() == "query"
                && at.argument(0).is_some_and(|text| text.text().contains("statement_timeout"))
        })
    }

    /// The connection that the work uses is closed for good.
    pub fn is_destroyed(&self) -> bool {
        self.ends().iter().any(|end| matches!(end, End::Destroyed(name) if self.use_of(*name).is_some()))
    }

    fn ends(&self) -> Vec<End<'w>> {
        self.after
            .regions
            .iter()
            .filter(|region| self.is_near(**region))
            .flat_map(|region| self.ends_in(*region))
            .collect()
    }

    /// Work from a parameter is judged by the function that takes it, not by each of its callers.
    fn is_near(&self, place: At<'w>) -> bool {
        match &self.work.given {
            Some(Value::Parameter { parameter, .. }) => {
                parameter.function().is_some_and(|function| function.holds(place))
            }
            _ => true,
        }
    }

    /// The write that somebody else may now do at the same time.
    fn locked_write(&self) -> Option<At<'w>> {
        if let Some(Value::Parameter { parameter, .. }) = &self.work.given {
            let function = parameter.function()?;
            let users = self.world.users(function);
            let writes = |call: &At<'w>| {
                let given = self.world.argument_for(*parameter, &[], *call, function);
                given.is_some_and(|given| match self.world.value(given) {
                    Value::Code(code) => self.world.deeds(code).list.iter().any(|deed| deed.is_write()),
                    _ => false,
                })
            };
            return users.calls.iter().any(writes).then_some(self.work.site);
        }
        self.deeds.iter().find(|deed| deed.is_write()).map(|deed| deed.site)
    }

    /// The first place where the work uses a variable.
    fn use_of(&self, name: Name<'w>) -> Option<At<'w>> {
        let work = self.work.site;
        let Some(body) = self.work.body else {
            let ended = work
                .all()
                .filter(|at| matches!(at.kind(), AstKind::AwaitExpression(_)) && at.function() == work.function());
            let ended: Vec<At<'w>> = ended.collect();
            let is_used = |at: At<'w>| at.is_name() && !ended.iter().any(|ended| ended.holds(at));
            let names = self.lent_names(name);
            let uses_one = work.all().filter(|at| is_used(*at)).filter_map(At::name).any(|used| names.contains(&used));
            return uses_one.then_some(work);
        };
        let names = self.lent_names(name);
        let calls = body.all().filter(|at| matches!(at.kind(), AstKind::CallExpression(_)));
        let mut using = calls.filter(|call| names.iter().any(|name| call.reads(*name)));
        let first = using.next()?;
        Some(using.take_while(|inner| first.holds(*inner)).last().unwrap_or(first))
    }

    /// The names of the same thing in the functions that it is lent to.
    fn lent_names(&self, name: Name<'w>) -> Vec<Name<'w>> {
        let lent = self.after.lent.iter().filter_map(|lent| {
            let index = lent.call.arguments().iter().position(|argument| argument.name() == Some(name))?;
            lent.callback.parameters().get(index)?.bound()
        });
        std::iter::once(name).chain(lent).collect()
    }

    fn ends_in(&self, region: At<'w>) -> Vec<End<'w>> {
        let calls = region.own().filter(|at| matches!(at.kind(), AstKind::CallExpression(_)));
        calls.filter_map(|call| self.end(call)).collect()
    }

    fn end(&self, call: At<'w>) -> Option<End<'w>> {
        let callee = call.callee()?;
        let Some((object, method)) = callee.member() else {
            return self.world.thing(callee).filter(|thing| thing.lib == Lib::Release).map(|_| End::Lock);
        };
        let thing = self.world.thing(object)?;
        let name = object.name();
        match (thing.lib, method) {
            (Lib::PgConnection, "release") if !call.arguments().is_empty() => Some(End::Destroyed(name?)),
            (Lib::PgConnection, "release") => Some(End::Connection(name?, format!("{}.release(true)", object.text()))),
            (Lib::MysqlConnection, "destroy") => Some(End::Destroyed(name?)),
            (Lib::MysqlConnection, "release") => Some(End::Connection(name?, format!("{}.destroy()", object.text()))),
            (Lib::TypeormRunner, "release" | "rollbackTransaction") => Some(End::Connection(name?, String::new())),
            (lib, "query") if LEASED.contains(&lib) => {
                let text = self.world.string(call.argument(0)?)?;
                text.trim()
                    .to_ascii_lowercase()
                    .starts_with("rollback")
                    .then_some(End::Connection(name?, String::new()))
            }
            (Lib::Mutex | Lib::RedisLock, "release" | "unlock") => Some(End::Lock),
            (Lib::Redis | Lib::RedisClient, "del" | "unlink") => self.is_simple_lock(call).then_some(End::Lock),
            _ => None,
        }
    }

    /// `redis.set(key, .., 'NX')` earlier in the function that deletes the key.
    fn is_simple_lock(&self, call: At<'w>) -> bool {
        let (Some(function), Some(key)) = (call.function(), call.argument(0)) else { return false };
        function.own().any(|at| {
            let is_exclusive = |argument: &At<'w>| argument.text().to_ascii_uppercase().contains("NX");
            matches!(at.kind(), AstKind::CallExpression(_))
                && matches!(at.called(), "set" | "setnx" | "setNX")
                && at.argument(0).is_some_and(|set| set.text() == key.text())
                && (at.called() != "set" || at.arguments().iter().skip(2).any(is_exclusive))
        })
    }

    /// The wait runs in a function that a transaction calls, which rolls back when the function fails.
    fn ended_transaction(&self) -> Option<(At<'w>, String)> {
        self.after.lent.iter().filter(|lent| self.is_near(lent.call)).find_map(|lent| {
            let Callee::Method { thing, names } = self.world.callee(lent.call) else { return None };
            let is_open = matches!(thing.lib, Lib::Drizzle | Lib::DrizzleTx | Lib::TypeormSource | Lib::TypeormManager);
            if !is_open || names.last() != Some(&"transaction") {
                return None;
            }
            let given = lent.callback.parameters().into_iter().find_map(At::bound)?;
            Some((self.use_of(given)?, String::new()))
        })
    }

    fn runs_under_lock(&self) -> bool {
        self.after.lent.iter().filter(|lent| self.is_near(lent.call)).any(|lent| match self.world.callee(lent.call) {
            Callee::Method { thing, names } => thing.lib == Lib::Mutex && names == ["runExclusive"],
            _ => false,
        })
    }

    /// `statement_timeout` of the pool ends a query before the wait is over.
    fn database_stops(&self, site: At<'w>) -> bool {
        let Callee::Method { thing, names } = self.world.callee(site) else { return false };
        if thing.lib != Lib::PgConnection || names != ["query"] {
            return false;
        }
        let pool = thing.made.callee().and_then(At::member).and_then(|(pool, _)| self.world.thing(pool));
        let options = pool.and_then(|pool| self.world.object(pool.made.argument(0)?));
        let own = options.and_then(|options| {
            self.world.property(options, "statement_timeout").or(self.world.property(options, "query_timeout"))
        });
        let limit = |wait: &Wait<'w>| self.world.number(wait.limit?);
        own.is_some_and(|own| match (self.world.number(own), limit(self.wait)) {
            (Some(own), Some(limit)) => own <= limit,
            _ => true,
        })
    }
}
