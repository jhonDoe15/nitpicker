use super::super::{Effect, Sink, Walk};
use crate::typescript::outside_transaction::query;
use crate::typescript::outside_transaction::report::{self, Fix};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(super) fn mikro(&mut self, expression: &'a Expression<'a>, runs: bool) -> bool {
        let (root, links) = query::chain(expression);
        let connection = links
            .iter()
            .position(|link| link.name == "getConnection" && link.call.is_some());
        let Some(execute) = connection
            .and_then(|at| links.get(at + 1))
            .filter(|link| link.name == "execute")
        else {
            return false;
        };
        let short = execute.call.is_some_and(|call| call.arguments.len() < 4);
        if short && runs && self.active {
            let text = self.world.module(self.module).text;
            let start = root.span().start;
            let name: String = text[start as usize..execute.end as usize].split_whitespace().collect();
            let writes = execute
                .call
                .and_then(|call| call.arguments.first())
                .and_then(|given| given.as_expression());
            let sql = writes
                .map(|given| query::tables::sql_of(given, text))
                .unwrap_or_default();
            let writes = query::tables::read_sql(&sql).is_some_and(|found| found.0);
            if matches!(self.sink, Sink::Collect(_)) {
                let effect = Effect {
                    writes,
                    table: String::new(),
                    exempt: false,
                    module: self.module,
                    at: start,
                };
                self.record(effect);
            } else {
                let message = report::query(&name, self.handle.as_deref(), writes, Fix::MikroExecute);
                self.add(start, message);
            }
        }
        true
    }
}
