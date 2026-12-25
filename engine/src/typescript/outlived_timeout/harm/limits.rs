//! The limits that a database is given, so that a query ends before the wait does.
use super::Case;
use crate::typescript::outlived_timeout::known::callee::Callee;
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

impl<'w> Case<'_, 'w> {
    /// The query, its connection or its pool has a limit that is over first.
    pub fn database_stops(&self, site: At<'w>) -> bool {
        if site
            .function()
            .is_some_and(|function| self.sets_limit(function, Some(site)))
        {
            return true;
        }
        let Callee::Method { thing, names } = self.world.callee(site) else {
            return false;
        };
        if thing.lib != Lib::PgConnection || names != ["query"] {
            return false;
        }
        let pool = thing
            .made
            .callee()
            .and_then(At::member)
            .and_then(|(pool, _)| self.world.thing(pool));
        let options = pool.and_then(|pool| pool.made.argument(0));
        self.has_limit(site.argument(0), &["query_timeout"])
            || self.has_limit(options, &["statement_timeout", "query_timeout"])
            || self.is_in_options(options)
            || self
                .made_elsewhere(thing.made, site)
                .is_some_and(|helper| self.sets_limit(helper, None))
            || pool.is_some_and(|pool| self.greets_with_limit(pool.made))
    }

    /// The helper that takes the connection from the pool.
    fn made_elsewhere(&self, made: At<'w>, site: At<'w>) -> Option<At<'w>> {
        made.function().filter(|maker| site.function() != Some(*maker))
    }

    fn has_limit(&self, options: Option<At<'w>>, names: &[&str]) -> bool {
        let Some(shown) = options.and_then(|options| self.world.object(options)) else {
            return false;
        };
        let own = names.iter().find_map(|name| self.world.property(shown, name));
        own.is_some_and(|own| self.is_shorter(self.world.number(own)))
    }

    /// `options: '-c statement_timeout=4000'`.
    fn is_in_options(&self, options: Option<At<'w>>) -> bool {
        let shown = options.and_then(|options| self.world.object(options));
        let written = shown.and_then(|shown| self.world.string(self.world.property(shown, "options")?));
        written.is_some_and(|written| self.is_set_in(&written))
    }

    /// `pool.on('connect', (client) => client.query('set statement_timeout = 4000'))`.
    fn greets_with_limit(&self, pool: At<'w>) -> bool {
        let around = pool.up();
        let AstKind::VariableDeclarator(it) = around.kind() else {
            return false;
        };
        let name = it.id.get_binding_identifier().and_then(|bound| around.to(bound).name());
        name.into_iter().flat_map(Name::uses).any(|used| {
            let call = used.up().parent();
            matches!(used.up().member(), Some((_, "on" | "once")))
                && call.argument(0).is_some_and(|event| event.text().contains("connect"))
                && call.argument(1).is_some_and(|greeting| self.is_set_in(greeting.text()))
        })
    }

    /// `set statement_timeout = 30000` in a function, before the query when that is in the same one.
    fn sets_limit(&self, function: At<'w>, site: Option<At<'w>>) -> bool {
        function
            .own()
            .filter(|at| site.is_none_or(|site| at.span().end <= site.span().start))
            .filter(|at| matches!(at.kind(), AstKind::CallExpression(_)) && at.called() == "query")
            .any(|call| call.argument(0).is_some_and(|text| self.is_set_in(text.text())))
    }

    fn is_set_in(&self, text: &str) -> bool {
        static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)statement_timeout\s*(?:=|\bto\b)?\s*'?(\d+)?\s*(ms|s|min)?\b").expect("pattern")
        });
        LIMIT.captures(text).is_some_and(|found| {
            let unit = match found.get(2).map(|unit| unit.as_str()) {
                Some("s") => 1_000.0,
                Some("min") => 60_000.0,
                _ => 1.0,
            };
            self.is_shorter(
                found
                    .get(1)
                    .and_then(|count| count.as_str().parse::<f64>().ok())
                    .map(|count| count * unit),
            )
        })
    }

    /// Whether a limit is over before the wait, or may be. Zero is no limit.
    fn is_shorter(&self, own: Option<f64>) -> bool {
        match (own, self.limit()) {
            (Some(0.0), _) => false,
            (Some(own), Some(limit)) => own <= limit,
            _ => true,
        }
    }
}
