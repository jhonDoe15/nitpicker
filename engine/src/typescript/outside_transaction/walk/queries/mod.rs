mod mikro;
mod resolve;

use super::calls::OVER_ARRAYS;
use super::{Effect, Sink, Walk};
use crate::typescript::outside_transaction::query::{self, Carried, Link};
use crate::typescript::outside_transaction::report::{self, Fix};
use crate::typescript::outside_transaction::things::packages::{argument, text_of};
use crate::typescript::outside_transaction::things::{Library, Source, Thing};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_span::GetSpan;
use regex::Regex;
use resolve::{Found, database};
use std::sync::LazyLock;

static CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:(?:\.\s*transaction|\[[^\]]*\])\s*)?(?:\?\?|\|\||&&)?=(?:[^=]|$)"#).expect("valid")
});

fn changed(text: &str, start: usize, end: usize) -> bool {
    CHANGE.is_match(&text[end..]) || text[..start].trim_end().ends_with("Object.assign(")
}

fn repository_of<'a>(link: &Link<'a>) -> Thing<'a> {
    let given = link.call.and_then(|call| argument(&call.arguments, 0));
    let entity = given.and_then(text_of).unwrap_or_default();
    Thing::Repository(Source::Default, entity.to_string())
}

impl<'a> Walk<'_, '_, 'a, '_> {
    fn name(&mut self, expression: &'a Expression<'a>, found: &Found<'a>, link: usize) -> String {
        if matches!(query::root_of(expression), Expression::TaggedTemplateExpression(_)) {
            return "sql".to_string();
        }
        let end = found.links[link..]
            .iter()
            .find(|link| !link.name.is_empty())
            .map_or(found.root, |link| link.end);
        let text = self.world.module(self.module).text;
        text[found.root as usize..end as usize].split_whitespace().collect()
    }

    fn carried(&mut self, call: &'a CallExpression<'a>, method: &str, row: bool) -> Carried {
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let mut resolve = |id: &IdentifierReference| {
            let symbol = scoping.get_reference(id.reference_id.get()?).symbol_id()?;
            let declared = scoping.symbol_declaration(symbol);
            let AstKind::VariableDeclarator(found) = current.semantic.nodes().kind(declared) else {
                return None;
            };
            let extended = scoping.get_resolved_references(symbol).any(|reference| {
                let span = current.semantic.nodes().kind(reference.node_id()).span();
                changed(current.text, span.start as usize, span.end as usize)
            });
            let mut none = |_: &IdentifierReference| None;
            Some(match query::options::expression(found.init.as_ref()?, &mut none) {
                Carried::No if extended => Carried::Unreadable,
                other => other,
            })
        };
        query::carried(call, query::position(method, row), &mut resolve)
    }

    fn note_written(&mut self, found: &Found<'a>) {
        let Some(library) = self.client.library else { return };
        let text = self.world.module(self.module).text;
        let repository = found.links.iter().position(|link| link.name == "getRepository");
        let (thing, links) = match repository.filter(|_| library == Library::TypeOrm) {
            Some(at) => (repository_of(&found.links[at]), &found.links[at + 1..]),
            None => (found.thing.clone(), &found.links[..]),
        };
        let Some(query) = query::classify(library, text, &thing, links) else {
            return;
        };
        let table = match library {
            Library::Prisma => query.link.checked_sub(1).map(|before| links[before].name.to_string()),
            _ => Some(query.table),
        };
        if let Some(table) = table.filter(|table| query.writes && !table.is_empty()) {
            self.written.insert(table.to_lowercase());
        }
    }

    pub(super) fn query(&mut self, expression: &'a Expression<'a>, runs: bool, at: Option<u32>) -> bool {
        let Some(library) = self.client.library else {
            return false;
        };
        if library == Library::Mikro {
            return self.mikro(expression, runs);
        }
        let Some(found) = self.resolve(expression) else {
            return false;
        };
        if self.taint.refers(expression.span()) {
            self.note_written(&found);
        }
        let outer_path = self.is_outer_path(&found.thing);
        if !database(&found.thing) && !outer_path {
            return false;
        }
        let own = match &found.thing {
            Thing::Client(client) | Thing::Part(client) => client.library.unwrap_or(library),
            Thing::Repository(..) | Thing::Manager(_) | Thing::Runner(_) | Thing::Record(_) => Library::TypeOrm,
            Thing::Model(_) | Thing::Row(_) => Library::Sequelize,
            _ => library,
        };
        let text = self.world.module(self.module).text;
        let tagged_sql = matches!(query::root_of(expression), Expression::TaggedTemplateExpression(_));
        let classified = if tagged_sql {
            let span = query::root_of(expression).span();
            let sql = &text[span.start as usize..span.end as usize];
            let read = query::tables::read_sql(sql.trim_start_matches("sql"));
            read.map(|(writes, table)| query::Query { writes, table, link: 0 })
        } else {
            query::classify(own, text, &found.thing, &found.links[found.from..]).map(|mut query| {
                query.link += found.from;
                query
            })
        };
        let Some(mut query) = classified else { return true };
        if own == Library::Prisma
            && found.links[query.link].tagged.is_none()
            && !found.links[query.link].name.starts_with('$')
        {
            let model = query.link.checked_sub(1).map(|before| found.links[before].name);
            query.table = model.unwrap_or_default().to_string();
        }
        if !runs || !self.active || own != library {
            return true;
        }
        let tainted = self.taint.refers(expression.span());
        let carried = match found.links[query.link].call {
            Some(call) if own == Library::Sequelize => {
                let row = matches!(found.thing, Thing::Row(_));
                self.carried(call, found.links[query.link].name, row)
            }
            _ => Carried::No,
        };
        let joined = match own {
            Library::Sequelize => carried != Carried::No,
            _ => tainted,
        };
        if joined {
            if query.writes && !query.table.is_empty() {
                self.written.insert(query.table.to_lowercase());
            }
            return true;
        }
        if !self.belongs(&found.thing) {
            return true;
        }
        let exempt = query.writes && (self.in_catch || self.survives || query::survives_rollback(&query.table));
        let at = at.unwrap_or(found.root);
        if matches!(self.sink, Sink::Collect(_)) {
            let effect = Effect {
                writes: query.writes,
                table: query.table,
                exempt,
                module: self.module,
                at,
            };
            self.record(effect);
            return true;
        }
        if exempt {
            return true;
        }
        let name = self.name(expression, &found, query.link);
        let handle = self.handle.clone();
        let repository = match (&found.thing, &handle) {
            (Thing::Repository(_, entity) | Thing::Record(entity), Some(handle)) if !entity.is_empty() => {
                let manager = match self.start {
                    Some(_) => format!("{handle}.manager"),
                    None => handle.clone(),
                };
                Some(format!("{manager}.getRepository({entity})"))
            }
            _ => None,
        };
        let fix = match (own, &repository) {
            (Library::Sequelize, _) => Fix::Options,
            (_, Some(target)) => Fix::CallOn(target),
            _ if tagged_sql => Fix::HandToExecute,
            _ => Fix::CallOnHandle,
        };
        let message = report::query(&name, handle.as_deref(), query.writes, fix);
        self.add(at, message);
        true
    }

    pub(super) fn deferred(&mut self, id: &'a IdentifierReference<'a>) {
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let symbol = id
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        let Some(symbol) = symbol else { return };
        if self.env.contains_key(&(self.module, symbol)) {
            return;
        }
        let declared = scoping.symbol_declaration(symbol);
        let AstKind::VariableDeclarator(declarator) = current.semantic.nodes().kind(declared) else {
            return;
        };
        let Some(init) = &declarator.init else { return };
        let inside = self.body.contains_inclusive(init.span());
        let collects = match init.get_inner_expression() {
            Expression::ArrayExpression(_) => true,
            Expression::CallExpression(call) => call
                .callee
                .get_inner_expression()
                .as_member_expression()
                .and_then(|member| member.static_property_name())
                .is_some_and(|name| name.as_str().is_some_and(|name| OVER_ARRAYS.contains(&name))),
            _ => false,
        };
        if collects {
            if inside {
                self.expression(init, true);
            }
            return;
        }
        let eager = matches!(self.client.library, Some(Library::Sequelize | Library::TypeOrm));
        if matches!(init.get_inner_expression(), Expression::CallExpression(_)) && (inside || !eager) {
            self.query(init.get_inner_expression(), true, (!inside).then_some(id.span.start));
        }
    }
}
