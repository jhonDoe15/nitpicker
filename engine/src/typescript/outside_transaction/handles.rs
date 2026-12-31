use super::openers::Opening;
use super::things::{Callable, Client, Library, World};
use super::walk::Transaction;
use crate::typescript::value_flow::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, IdentifierReference};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use regex::Regex;
use std::rc::Rc;

fn inferred(body: &str, handle: &str) -> Option<Library> {
    let used = |methods: &str| {
        let pattern = format!(r"\b{}\s*\.\s*(?:{methods})\b", regex::escape(handle));
        Regex::new(&pattern).is_ok_and(|pattern| pattern.is_match(body))
    };
    let called = Regex::new(&format!(r"\b{}\s*\(", regex::escape(handle)));
    if used("insert|update|delete|select|selectDistinct|query|execute") {
        Some(Library::Drizzle)
    } else if used("selectFrom|insertInto|updateTable|deleteFrom") {
        Some(Library::Kysely)
    } else if used("save|getRepository|findOne|findOneBy") {
        Some(Library::TypeOrm)
    } else {
        called
            .is_ok_and(|called| called.is_match(body))
            .then_some(Library::Knex)
    }
}

pub struct Site<'s, 'a> {
    pub module: usize,
    pub call: &'a CallExpression<'a>,
    pub found: &'s Opening<'a>,
}

pub fn with_library(client: Rc<Client>, body: &str, handle: Option<&str>) -> Option<Rc<Client>> {
    if client.library.is_some() {
        return Some(client);
    }
    let mut known = (*client).clone();
    known.library = Some(inferred(body, handle?)?);
    Some(Rc::new(known))
}

pub fn committed(text: &str, opened: &Transaction) -> bool {
    let handle = opened.handle.as_deref().unwrap_or_default();
    [".commit(", ".rollback("]
        .iter()
        .any(|end| text.contains(&format!("{handle}{end}")))
}

fn enclosing<'a>(current: &Module<'a>, call: &CallExpression) -> Option<Callable<'a>> {
    let mut above = current.semantic.nodes().ancestors(call.node_id.get());
    above.find_map(|above| match above.kind() {
        AstKind::Function(function) => Some(Callable::Declared(function)),
        AstKind::ArrowFunctionExpression(arrow) => Some(Callable::Arrow(arrow)),
        _ => None,
    })
}

fn declared(current: &Module, id: &IdentifierReference) -> Option<SymbolId> {
    let scoping = current.semantic.scoping();
    scoping.get_reference(id.reference_id.get()?).symbol_id()
}

fn bound(current: &Module, call: &CallExpression) -> Option<(String, SymbolId)> {
    let mut above = current.semantic.nodes().ancestors(call.node_id.get()).take(3);
    above.find_map(|above| match above.kind() {
        AstKind::VariableDeclarator(declarator) => {
            let id = declarator.id.get_binding_identifier()?;
            Some((id.name.to_string(), id.symbol_id.get()?))
        }
        AstKind::AssignmentExpression(assigned) => match &assigned.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => Some((id.name.to_string(), declared(current, id)?)),
            _ => None,
        },
        _ => None,
    })
}

fn handle_of(current: &Module, site: &Site) -> Option<(String, SymbolId)> {
    if site.found.method != "startTransaction" {
        return bound(current, site.call);
    }
    let Expression::Identifier(runner) = site.found.object.get_inner_expression() else {
        return None;
    };
    Some((runner.name.to_string(), declared(current, runner)?))
}

pub fn by_hand<'a>(world: &mut World<'_, 'a>, site: &Site<'_, 'a>, client: Rc<Client>) -> Option<Transaction<'a>> {
    let current = world.module(site.module);
    let function = enclosing(&current, site.call)?;
    let (handle, symbol) = handle_of(&current, site)?;
    let span = function.span();
    let body = current.text.get(span.start as usize..span.end as usize)?;
    Some(Transaction {
        client: with_library(client, body, Some(&handle))?,
        handle: Some(handle),
        handles: vec![symbol],
        module: site.module,
        function,
        start: Some(site.call.span().start),
    })
}
