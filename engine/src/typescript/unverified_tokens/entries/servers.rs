//! Express, Fastify, Hono and socket servers: routes, what is registered before them, and where routers are mounted.
use super::{Chain, Runs, Sources, Step, Takes};
use crate::typescript::value_flow::{Export, Module, Project, Top, route_path, segments};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use std::collections::HashMap;

const VERBS: [&str; 7] = ["get", "post", "put", "patch", "delete", "all", "options"];
const HOOKS: [&str; 3] = ["onRequest", "preHandler", "preValidation"];

#[derive(Clone, PartialEq, Eq, Hash)]
struct Router {
    module: usize,
    name: String,
}

struct Registered<'a> {
    on: Router,
    at: u32,
    path: Option<String>,
    steps: Vec<&'a Expression<'a>>,
}

#[derive(Default)]
struct Found<'a> {
    routes: Vec<Registered<'a>>,
    uses: Vec<Registered<'a>>,
    hooks: Vec<Registered<'a>>,
}

fn text_of(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(text) => text.value.as_str().map(String::from),
        Expression::ArrayExpression(list) => list
            .elements
            .first()
            .and_then(|first| first.as_expression())
            .and_then(text_of),
        _ => None,
    }
}

fn root(expression: &Expression) -> String {
    let mut chain = Vec::new();
    segments(expression, &mut chain);
    chain.into_iter().next().unwrap_or_default()
}

fn registration<'a>(module: usize, call: &'a CallExpression<'a>, found: &mut Found<'a>) {
    let Some(member) = call.callee.as_member_expression() else {
        return;
    };
    let Some(method) = member.static_property_name().and_then(oxc_str::JSStr::as_str) else {
        return;
    };
    let arguments: Vec<&'a Expression<'a>> = call.arguments.iter().filter_map(Argument::as_expression).collect();
    let registered = Registered {
        on: Router {
            module,
            name: root(member.object()),
        },
        at: call.span.start,
        path: arguments.first().and_then(|first| text_of(first)),
        steps: arguments,
    };
    if VERBS.contains(&method) {
        found
            .routes
            .extend(registered.routed(method, route_path(member.object())));
    } else {
        found.other(method, registered);
    }
}

impl<'a> Registered<'a> {
    fn without(mut self, skipped: usize) -> Registered<'a> {
        self.steps.drain(..skipped.min(self.steps.len()));
        self
    }

    /// A route of an HTTP verb, when it has a path and something to run.
    fn routed(self, method: &str, of_route: Option<String>) -> Option<Registered<'a>> {
        let skipped = usize::from(self.path.is_some());
        let is_path = |path: &String| path.starts_with('/') || path == "*";
        let path = self.path.clone().or(of_route).filter(is_path)?;
        let path = Some(format!("{} {path}", method.to_uppercase()));
        (self.steps.len() > skipped).then(|| Registered { path, ..self }.without(skipped))
    }
}

impl<'a> Found<'a> {
    /// `use`, a mounted `route`, a hook or a socket connection.
    fn other(&mut self, method: &str, registered: Registered<'a>) {
        let first = registered.path.clone();
        let unnamed = |registered: Registered<'a>| Registered {
            path: None,
            ..registered.without(1)
        };
        match method {
            "use" => {
                let skipped = usize::from(first.is_some());
                self.uses.push(registered.without(skipped));
            }
            "route" if registered.steps.len() > 1 => self.uses.push(registered.without(1)),
            "addHook" if first.as_deref().is_some_and(|hook| HOOKS.contains(&hook)) => {
                self.hooks.push(unnamed(registered));
            }
            "on" if first.as_deref() == Some("connection") => self.routes.push(unnamed(registered)),
            _ => {}
        }
    }
}

/// Whether a name of a module stands for a router, which answers nothing until it is mounted.
fn is_router(module: &Module, name: &str) -> bool {
    let Some(Top::Variable(declarator)) = module.tops.get(name) else {
        return false;
    };
    let Some(init) = &declarator.init else {
        return false;
    };
    let mut chain = Vec::new();
    segments(init, &mut chain);
    chain.last().is_some_and(|last| last == "Router")
}

/// The router that an argument of `use` names, here or in the module it is imported from.
fn mounted(project: &mut Project<'_>, module: usize, expression: &Expression) -> Option<Router> {
    let Expression::Identifier(name) = expression else {
        return None;
    };
    let source = project.modules[module].clone();
    if is_router(&source, &name.name) {
        return Some(Router {
            module,
            name: name.name.to_string(),
        });
    }
    let import = source.imports.get(name.name.as_str())?;
    let target = project.follow(module, &import.source)?;
    let found = project.modules[target].clone();
    let wanted = import.name.as_deref().unwrap_or("default");
    let local = match found.exports.get(wanted) {
        Some(Export::Local(local)) => local.clone(),
        _ => return None,
    };
    is_router(&found, &local).then_some(Router {
        module: target,
        name: local,
    })
}

fn covers(prefix: Option<&String>, path: Option<&String>) -> bool {
    let Some(prefix) = prefix else {
        return true;
    };
    let prefix = prefix.trim_end_matches('*').trim_end_matches('/');
    let Some(path) = path else {
        return prefix.is_empty();
    };
    let path = path.rsplit(' ').next().unwrap_or_default();
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

struct Mount<'a> {
    parent: Router,
    at: u32,
    path: Option<String>,
    router: Router,
    steps: Vec<&'a Expression<'a>>,
}

struct App<'a> {
    found: Found<'a>,
    /// The first place each router is mounted at.
    mounts: HashMap<Router, Mount<'a>>,
    uses: HashMap<Router, Vec<usize>>,
    hooks: HashMap<Router, Vec<usize>>,
}

/// A path answered on a router, registered at `at`.
struct Place<'p> {
    router: &'p Router,
    path: Option<&'p String>,
    at: u32,
}

fn steps_of<'a>(module: usize, expressions: &[&'a Expression<'a>]) -> Vec<Step<'a>> {
    let step = |expression: &&'a Expression<'a>| Step {
        module,
        runs: Runs::Value(expression),
        takes: Takes::Request,
    };
    expressions.iter().map(step).collect()
}

fn steps<'a>(registered: &Registered<'a>) -> Vec<Step<'a>> {
    steps_of(registered.on.module, &registered.steps)
}

fn by_router(registered: &[Registered]) -> HashMap<Router, Vec<usize>> {
    let mut found: HashMap<Router, Vec<usize>> = HashMap::new();
    for (at, one) in registered.iter().enumerate() {
        found.entry(one.on.clone()).or_default().push(at);
    }
    found
}

impl<'a> App<'a> {
    fn of(found: Found<'a>, mounts: Vec<Mount<'a>>) -> App<'a> {
        let mut first = HashMap::new();
        for mount in mounts {
            first.entry(mount.router.clone()).or_insert(mount);
        }
        App {
            uses: by_router(&found.uses),
            hooks: by_router(&found.hooks),
            found,
            mounts: first,
        }
    }

    /// What runs before a place is answered.
    fn before(&self, place: &Place, depth: usize) -> Option<Vec<Step<'a>>> {
        let mut found = Vec::new();
        match self.mounts.get(place.router) {
            Some(mount) if depth < 6 => {
                let above = Place {
                    router: &mount.parent,
                    path: mount.path.as_ref(),
                    at: mount.at,
                };
                found = self.before(&above, depth + 1)?;
                found.extend(steps_of(mount.parent.module, &mount.steps));
            }
            _ => {}
        }
        let here = self.uses.get(place.router).into_iter().flatten();
        let here = here
            .map(|at| &self.found.uses[*at])
            .filter(|one| one.at < place.at && covers(one.path.as_ref(), place.path));
        found.extend(here.flat_map(steps));
        Some(found)
    }

    fn hooks_of(&self, router: &Router) -> impl Iterator<Item = Step<'a>> {
        let hooks = self.hooks.get(router).into_iter().flatten();
        hooks.flat_map(|at| steps(&self.found.hooks[*at]))
    }

    fn chain(&self, route: &Registered<'a>) -> Option<Chain<'a>> {
        let place = Place {
            router: &route.on,
            path: route.path.as_ref(),
            at: route.at,
        };
        let before = self.before(&place, 0)?;
        let mut own = steps(route);
        let mut chain = Chain::of(own.pop()?);
        if route.path.is_none() {
            chain.main.takes = Takes::Connection;
        }
        chain.gates = self.hooks_of(&route.on).chain(before).chain(own).collect();
        Some(chain)
    }
}

fn registrations<'a>(sources: &Sources<'a>) -> Found<'a> {
    let mut found = Found::default();
    for (module, source, _) in sources {
        for node in source.semantic.nodes().iter() {
            if let AstKind::CallExpression(call) = node.kind() {
                registration(*module, call, &mut found);
            }
        }
    }
    found
}

/// Takes the routers out of what each `use` runs, and says where each is mounted.
fn mounts<'a>(project: &mut Project<'a>, uses: &mut [Registered<'a>]) -> Vec<Mount<'a>> {
    let mut mounts = Vec::new();
    for one in uses {
        let mut kept = Vec::new();
        let before = mounts.len();
        for expression in std::mem::take(&mut one.steps) {
            match mounted(project, one.on.module, expression) {
                Some(router) => mounts.push(Mount {
                    parent: one.on.clone(),
                    at: one.at,
                    path: one.path.clone(),
                    router,
                    steps: kept.clone(),
                }),
                None => kept.push(expression),
            }
        }
        if mounts.len() == before {
            one.steps = kept;
        }
    }
    mounts
}

pub fn chains<'a>(project: &mut Project<'a>, sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let mut found = registrations(sources);
    let mounts = mounts(project, &mut found.uses);
    let app = App::of(found, mounts);
    let mut chains = Vec::new();
    for route in &app.found.routes {
        let source = &project.modules[route.on.module];
        let unplaced = is_router(source, &route.on.name) && !app.mounts.contains_key(&route.on);
        if !unplaced {
            chains.extend(app.chain(route));
        }
    }
    chains
}
