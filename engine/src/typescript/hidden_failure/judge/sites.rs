use super::quiet::{self, Caught, is_quiet};
use super::{flows, work};
use crate::typescript::hidden_failure::consumers::origin;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use std::collections::HashMap;

const MAX_CALLS: usize = 3;

#[derive(Clone, Copy)]
pub struct Site<'w> {
    pub region: At<'w>,
    pub protected: At<'w>,
    pub handler: Option<At<'w>>,
    pub start: u32,
    pub returns: bool,
    pub is_empty: bool,
}

impl<'w> Site<'w> {
    pub fn of_call(call: At<'w>) -> Site<'w> {
        Site {
            region: call,
            protected: call,
            handler: None,
            start: call.span().start,
            returns: false,
            is_empty: false,
        }
    }
}

fn read<'w>(world: &World<'w>, site: &mut Site<'w>, handler: At<'w>) -> bool {
    let mut caught = Caught {
        collects: true,
        ..Caught::default()
    };
    let is_hidden = match handler.body() {
        Some(body) => {
            let is_value = !matches!(body.kind(), AstKind::FunctionBody(_));
            let is_nothing = is_value && matches!(body.text(), "undefined" | "{}");
            caught.returns = is_value && !matches!(body.kind(), AstKind::CallExpression(_)) && !is_nothing;
            is_quiet(world, body, &mut caught)
        }
        None => is_quiet(world, handler, &mut caught),
    };
    site.returns = caught.returns;
    site.is_empty = !caught.does_something && !caught.returns;
    is_hidden
        && caught
            .written
            .into_iter()
            .filter(|name| !handler.holds(name.declaration()))
            .all(|name| {
                let after = site.region.span().end;
                let is_list = matches!(name.declaration().kind(), AstKind::VariableDeclarator(it)
                    if matches!(it.init, Some(Expression::ArrayExpression(_) | Expression::NewExpression(_))));
                if is_list {
                    flows::is_only_told(world, name, after)
                } else {
                    flows::ends_after(world, name, after)
                }
            })
}

fn tried<'w>(world: &World<'w>, at: At<'w>) -> Option<Site<'w>> {
    let AstKind::TryStatement(it) = at.kind() else {
        return None;
    };
    let clause = at.to(&**it.handler.as_ref()?);
    let AstKind::CatchClause(caught) = clause.kind() else {
        return None;
    };
    let body = at.to(&*caught.body);
    let mut site = Site {
        region: at,
        protected: at.to(&*it.block),
        handler: Some(body),
        start: clause.span().start,
        returns: false,
        is_empty: false,
    };
    read(world, &mut site, body).then_some(site)
}

fn chained<'w>(world: &World<'w>, at: At<'w>) -> Option<Site<'w>> {
    let (object, method) = at.callee()?.member()?;
    if method != "catch" {
        return None;
    }
    let given = at.argument(0)?;
    let handler = origin::function(world, given).unwrap_or(given);
    let AstKind::StaticMemberExpression(member) = at.callee()?.kind() else {
        return None;
    };
    let mut site = Site {
        region: at,
        protected: object,
        handler: Some(handler),
        start: member.property.span.start,
        returns: false,
        is_empty: false,
    };
    if handler.is_function() {
        return read(world, &mut site, handler).then_some(site);
    }
    let is_console = handler
        .member()
        .is_some_and(|(object, _)| words(object.text()).last().is_some_and(|word| quiet::is_logger(word)));
    is_console.then_some(site)
}

pub fn hidden<'w>(world: &World<'w>, function: At<'w>) -> Vec<Site<'w>> {
    function
        .all()
        .filter_map(|at| match at.kind() {
            AstKind::TryStatement(_) => tried(world, at),
            AstKind::CallExpression(_) => chained(world, at),
            _ => None,
        })
        .collect()
}

#[derive(Default)]
pub struct Helpers {
    known: HashMap<((usize, usize), usize), Option<bool>>,
}

impl Helpers {
    pub fn hiding<'w>(&mut self, world: &World<'w>, call: At<'w>) -> Option<(At<'w>, bool)> {
        let function = origin::function(world, call.callee()?)?;
        self.hides(world, function, MAX_CALLS)
            .map(|answers| (function, answers))
    }

    fn hides<'w>(&mut self, world: &World<'w>, function: At<'w>, left: usize) -> Option<bool> {
        if let Some(known) = self.known.get(&(function.key(), left)) {
            return *known;
        }
        if left == 0 || !world.step(1) {
            return None;
        }
        self.known.insert((function.key(), left), None);
        let body = work::Body::of(world, function, None);
        let own = hidden(world, function)
            .into_iter()
            .find(|site| body.stands_alone(site.region))
            .map(|_| answers(function));
        let found = own.or_else(|| self.delegated(world, &body, left));
        self.known.insert((function.key(), left), found);
        found
    }
}

impl Helpers {
    fn delegated<'w>(&mut self, world: &World<'w>, body: &work::Body<'w, '_>, left: usize) -> Option<bool> {
        let [only] = body.units()[..] else { return None };
        let is_call = matches!(only.kind(), AstKind::CallExpression(_));
        if !is_call || body.is_one_of_many(only) || !flows::ends_quietly(world, only) {
            return None;
        }
        let called = origin::function(world, only.callee()?)?;
        self.hides(world, called, left - 1)
    }
}

fn answers(function: At) -> bool {
    function.all().any(|inner| {
        matches!(inner.kind(), AstKind::ReturnStatement(it) if it.argument.is_some())
            && inner.function() == Some(function)
    })
}
