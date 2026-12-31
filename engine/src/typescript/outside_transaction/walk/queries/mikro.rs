use super::super::{Effect, Sink, Walk};
use crate::typescript::outside_transaction::chain::{Link, chain};
use crate::typescript::outside_transaction::query;
use crate::typescript::outside_transaction::report::{self, Fix, Outside};
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

fn connection_execute<'l, 'a>(links: &'l [Link<'a>], alias: bool) -> Option<&'l Link<'a>> {
    let connection = links
        .iter()
        .position(|link| link.name == "getConnection" && link.call.is_some());
    let at = match connection {
        Some(at) => links.get(at + 1),
        None => links.first().filter(|_| alias),
    };
    at.filter(|link| link.name == "execute")
}

impl<'a> Walk<'_, '_, 'a, '_> {
    fn connection_alias(&self, root: &Expression) -> bool {
        let Expression::Identifier(id) = root else { return false };
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let symbol = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = symbol else { return false };
        let declared = scoping.symbol_declaration(symbol);
        let span = current.semantic.nodes().kind(declared).span();
        self.written_at(span).contains(".getConnection()")
    }

    pub(super) fn mikro(&mut self, expression: &'a Expression<'a>, runs: bool) -> bool {
        let (root, links) = chain(expression);
        let Some(execute) = connection_execute(&links, self.connection_alias(root)) else {
            return false;
        };
        let short = execute.call.is_some_and(|call| call.arguments.len() < 4);
        if short && runs && self.active {
            self.on_connection(Span::new(root.span().start, execute.end), execute);
        }
        true
    }

    fn sql_writes(&self, execute: &Link<'a>) -> bool {
        let text = self.world.module(self.module).text;
        let given = execute
            .call
            .and_then(|call| call.arguments.first())
            .and_then(|given| given.as_expression());
        let sql = given
            .map(|given| query::tables::sql_of(given, text))
            .unwrap_or_default();
        query::tables::read_sql(&sql).is_some_and(|found| found.0)
    }

    fn on_connection(&mut self, span: Span, execute: &Link<'a>) {
        let writes = self.sql_writes(execute);
        if matches!(self.sink, Sink::Collect(_)) {
            return self.record(Effect {
                writes,
                table: String::new(),
                exempt: false,
                module: self.module,
                at: span.start,
            });
        }
        let name = self.name_at(span);
        let message = report::query(&Outside {
            name: &name,
            handle: self.handle.as_deref(),
            writes,
            fix: Fix::MikroExecute,
        });
        self.add(span.start, message);
    }
}
