mod classify;
mod mikro;
mod resolve;

use super::Walk;
use super::calls::OVER_ARRAYS;
use crate::typescript::outside_transaction::chain::{Link, root_of};
use crate::typescript::outside_transaction::query::{self, Carried, Subject};
use crate::typescript::outside_transaction::things::packages::{argument, text_of};
use crate::typescript::outside_transaction::things::{Library, Source, Thing};
use crate::typescript::value_flow::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference, VariableDeclarator};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use regex::Regex;
use resolve::Found;
use std::sync::LazyLock;

static CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:(?:\.\s*transaction|\[[^\]]*\])\s*)?(?:\?\?|\|\||&&)?=(?:[^=]|$)").expect("valid")
});

fn changed(text: &str, start: usize, end: usize) -> bool {
    let after = text.get(end..).unwrap_or_default();
    let before = text.get(..start).unwrap_or_default();
    CHANGE.is_match(after) || before.trim_end().ends_with("Object.assign(")
}

fn extended(current: &Module, symbol: SymbolId) -> bool {
    let mut references = current.semantic.scoping().get_resolved_references(symbol);
    references.any(|reference| {
        let span = current.semantic.nodes().kind(reference.node_id()).span();
        changed(current.text, span.start as usize, span.end as usize)
    })
}

fn options_in(current: &Module, id: &IdentifierReference) -> Option<Carried> {
    let scoping = current.semantic.scoping();
    let symbol = scoping.get_reference(id.reference_id.get()?).symbol_id()?;
    let declared = scoping.symbol_declaration(symbol);
    let AstKind::VariableDeclarator(found) = current.semantic.nodes().kind(declared) else {
        return None;
    };
    let mut none = |_: &IdentifierReference| None;
    Some(match query::options::expression(found.init.as_ref()?, &mut none) {
        Carried::No if extended(current, symbol) => Carried::Unreadable,
        other => other,
    })
}

fn repository_of<'a>(link: &Link<'a>) -> Thing<'a> {
    let given = link.call.and_then(|call| argument(&call.arguments, 0));
    let entity = given.and_then(text_of).unwrap_or_default();
    Thing::Repository(Source::Default, entity.to_string())
}

fn collects(init: &Expression) -> bool {
    match init.get_inner_expression() {
        Expression::ArrayExpression(_) => true,
        Expression::CallExpression(call) => call
            .callee
            .get_inner_expression()
            .as_member_expression()
            .and_then(oxc_ast::ast::MemberExpression::static_property_name)
            .and_then(oxc_str::JSStr::as_str)
            .is_some_and(|name| OVER_ARRAYS.contains(&name)),
        _ => false,
    }
}

impl<'a> Walk<'_, '_, 'a, '_> {
    fn name(&mut self, expression: &'a Expression<'a>, found: &Found<'a>, link: usize) -> String {
        if matches!(root_of(expression), Expression::TaggedTemplateExpression(_)) {
            return "sql".to_string();
        }
        let end = found.links[link..]
            .iter()
            .find(|link| !link.name.is_empty())
            .map_or(found.root, |link| link.end);
        self.name_at(oxc_span::Span::new(found.root, end))
    }

    fn carried(&mut self, call: &'a CallExpression<'a>, method: &str, row: bool) -> Carried {
        let current = self.world.module(self.module);
        let mut resolve = |id: &IdentifierReference| options_in(&current, id);
        query::carried(call, query::position(method, row), &mut resolve)
    }

    fn note_written(&mut self, found: &Found<'a>) {
        let Some(library) = self.client.library else { return };
        let repository = found.links.iter().position(|link| link.name == "getRepository");
        let (thing, links) = match repository.filter(|_| library == Library::TypeOrm) {
            Some(at) => (repository_of(&found.links[at]), &found.links[at + 1..]),
            None => (found.thing.clone(), &found.links[..]),
        };
        let subject = Subject {
            text: self.world.module(self.module).text,
            thing: &thing,
            links,
        };
        let Some(query) = query::classify(library, &subject) else {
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

    fn declarator(&self, id: &IdentifierReference) -> Option<&'a VariableDeclarator<'a>> {
        let current = self.world.module(self.module);
        let scoping = current.semantic.scoping();
        let symbol = scoping.get_reference(id.reference_id.get()?).symbol_id()?;
        if self.env.contains_key(&(self.module, symbol)) {
            return None;
        }
        let declared = scoping.symbol_declaration(symbol);
        match current.semantic.nodes().kind(declared) {
            AstKind::VariableDeclarator(declarator) => Some(declarator),
            _ => None,
        }
    }

    pub(super) fn deferred(&mut self, id: &'a IdentifierReference<'a>) {
        let Some(init) = self.declarator(id).and_then(|found| found.init.as_ref()) else {
            return;
        };
        let inside = self.body.contains_inclusive(init.span());
        if collects(init) {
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
