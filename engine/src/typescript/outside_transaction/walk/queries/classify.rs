use super::super::{Effect, Sink, Walk};
use super::resolve::{Found, database};
use crate::typescript::outside_transaction::chain::root_of;
use crate::typescript::outside_transaction::query::{self, Carried, Query, Subject};
use crate::typescript::outside_transaction::report::{self, Fix, Outside};
use crate::typescript::outside_transaction::things::{Library, Thing};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

struct Seen<'f, 'a> {
    expression: &'a Expression<'a>,
    found: &'f Found<'a>,
    query: Query,
    own: Library,
}

fn library_of(thing: &Thing, outer: Library) -> Library {
    match thing {
        Thing::Client(client) | Thing::Part(client) => client.library.unwrap_or(outer),
        Thing::Repository(..) | Thing::Manager(_) | Thing::Runner(_) | Thing::Record(_) => Library::TypeOrm,
        Thing::Model(_) | Thing::Row(_) => Library::Sequelize,
        _ => outer,
    }
}

impl<'a> Walk<'_, '_, 'a, '_> {
    pub(in super::super) fn query(&mut self, expression: &'a Expression<'a>, runs: bool, at: Option<u32>) -> bool {
        let Some(library) = self.client.library else {
            return false;
        };
        if library == Library::Mikro {
            return self.mikro(expression, runs);
        }
        self.pooled(expression, runs, at)
    }

    fn pooled(&mut self, expression: &'a Expression<'a>, runs: bool, at: Option<u32>) -> bool {
        let Some(library) = self.client.library else {
            return false;
        };
        let Some(found) = self.resolve(expression) else {
            return false;
        };
        if self.taint.refers(expression.span()) {
            self.note_written(&found);
        }
        if !database(&found.thing) && !self.is_outer_path(&found.thing) {
            return false;
        }
        let own = library_of(&found.thing, library);
        let Some(query) = self.classified(expression, &found, own) else {
            return true;
        };
        if runs && self.active && own == library {
            let seen = Seen {
                expression,
                found: &found,
                query,
                own,
            };
            self.judge(seen, at.unwrap_or(found.root));
        }
        true
    }

    fn classified(&mut self, expression: &'a Expression<'a>, found: &Found<'a>, own: Library) -> Option<Query> {
        let root = root_of(expression);
        if matches!(root, Expression::TaggedTemplateExpression(_)) {
            let sql = self.written_at(root.span());
            let read = query::tables::read_sql(sql.trim_start_matches("sql"));
            return read.map(|(writes, table)| Query { writes, table, link: 0 });
        }
        let subject = Subject {
            text: self.world.module(self.module).text,
            thing: &found.thing,
            links: &found.links[found.from..],
        };
        let mut query = query::classify(own, &subject)?;
        query.link += found.from;
        let link = &found.links[query.link];
        if own == Library::Prisma && link.tagged.is_none() && !link.name.starts_with('$') {
            let model = query.link.checked_sub(1).map(|before| found.links[before].name);
            query.table = model.unwrap_or_default().to_string();
        }
        Some(query)
    }

    fn joined(&mut self, seen: &Seen<'_, 'a>) -> bool {
        if seen.own != Library::Sequelize {
            return self.taint.refers(seen.expression.span());
        }
        let link = &seen.found.links[seen.query.link];
        let Some(call) = link.call else { return false };
        let row = matches!(seen.found.thing, Thing::Row(_));
        self.carried(call, link.name, row) != Carried::No
    }

    fn judge(&mut self, seen: Seen<'_, 'a>, at: u32) {
        let writes = seen.query.writes;
        if self.joined(&seen) {
            if writes && !seen.query.table.is_empty() {
                self.written.insert(seen.query.table.to_lowercase());
            }
            return;
        }
        if !self.belongs(&seen.found.thing) {
            return;
        }
        let exempt = writes && (self.forgiven() || query::survives_rollback(&seen.query.table));
        if matches!(self.sink, Sink::Collect(_)) {
            return self.record(Effect {
                writes,
                table: seen.query.table,
                exempt,
                module: self.module,
                at,
            });
        }
        if !exempt {
            let message = self.message(&seen);
            self.add(at, message);
        }
    }

    fn repository_on_handle(&self, thing: &Thing) -> Option<String> {
        let (Thing::Repository(_, entity) | Thing::Record(entity)) = thing else {
            return None;
        };
        let handle = self.handle.as_deref().filter(|_| !entity.is_empty())?;
        let manager = match self.start {
            Some(_) => format!("{handle}.manager"),
            None => handle.to_string(),
        };
        Some(format!("{manager}.getRepository({entity})"))
    }

    fn message(&mut self, seen: &Seen<'_, 'a>) -> String {
        let name = self.name(seen.expression, seen.found, seen.query.link);
        let repository = self.repository_on_handle(&seen.found.thing);
        let tagged = matches!(root_of(seen.expression), Expression::TaggedTemplateExpression(_));
        let fix = match (seen.own, &repository) {
            (Library::Sequelize, _) => Fix::Options,
            (_, Some(target)) => Fix::CallOn(target),
            _ if tagged => Fix::HandToExecute,
            _ => Fix::CallOnHandle,
        };
        report::query(&Outside {
            name: &name,
            handle: self.handle.as_deref(),
            writes: seen.query.writes,
            fix,
        })
    }
}
