//! Express, Fastify, Hono and socket servers: routes, what is registered before them, and where routers are mounted.
use super::{Chain, Runs, Sources, Step, Takes};
use crate::typescript::value_flow::{Export, Function, Module, Project, Top, segments};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};

const VERBS: [&str; 7] = ["get", "post", "put", "patch", "delete", "all", "options"];
const HOOKS: [&str; 3] = ["onRequest", "preHandler", "preValidation"];

#[derive(Clone, PartialEq)]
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

fn route_path(object: &Expression) -> Option<String> {
    let Expression::CallExpression(call) = object else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    match (
        member.static_property_name().and_then(oxc_str::JSStr::as_str),
        call.arguments.first(),
    ) {
        (Some("route"), Some(Argument::StringLiteral(path))) => path.value.as_str().map(String::from),
        _ => route_path(member.object()),
    }
}

fn registration<'a>(module: usize, call: &'a CallExpression<'a>, found: &mut Found<'a>) {
    let Some(member) = call.callee.as_member_expression() else {
        return;
    };
    let Some(method) = member.static_property_name().and_then(oxc_str::JSStr::as_str) else {
        return;
    };
    let arguments: Vec<&'a Expression<'a>> = call.arguments.iter().filter_map(Argument::as_expression).collect();
    let on = Router {
        module,
        name: root(member.object()),
    };
    let first = arguments.first().and_then(|first| text_of(first));
    let register = |path: Option<String>, skipped: usize| Registered {
        on: on.clone(),
        at: call.span.start,
        path,
        steps: arguments.iter().skip(skipped).copied().collect(),
    };
    let is_path = |path: &String| path.starts_with('/') || path == "*";
    let listens = first.as_deref() == Some("connection") && method == "on";
    match method {
        "use" => found.uses.push(register(first.clone(), usize::from(first.is_some()))),
        "route" if arguments.len() > 1 => found.uses.push(register(first.clone(), 1)),
        "addHook" if first.as_deref().is_some_and(|hook| HOOKS.contains(&hook)) => {
            found.hooks.push(register(None, 1));
        }
        "on" if listens => found.routes.push(register(None, 1)),
        _ if VERBS.contains(&method) => {
            let routed = route_path(member.object());
            let skipped = usize::from(first.is_some());
            let path = first.clone().or(routed).filter(is_path);
            if path.is_some() && arguments.len() > skipped {
                let mut route = register(path, skipped);
                route.path = route.path.map(|path| format!("{} {path}", method.to_uppercase()));
                found.routes.push(route);
            }
        }
        _ => {}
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
    mounts: Vec<Mount<'a>>,
}

fn steps<'a>(registered: &Registered<'a>) -> Vec<Step<'a>> {
    let step = |expression: &&'a Expression<'a>| Step {
        module: registered.on.module,
        runs: Runs::Value(expression),
        takes: Takes::Request,
    };
    registered.steps.iter().map(step).collect()
}

impl<'a> App<'a> {
    /// What runs before `path` is answered on `router`, registered at `at`.
    fn before(&self, router: &Router, path: Option<&String>, at: u32, depth: usize) -> Option<Vec<Step<'a>>> {
        let mut found = Vec::new();
        let mount = self.mounts.iter().find(|mount| mount.router == *router);
        match mount {
            Some(mount) if depth < 6 => {
                found = self.before(&mount.parent, mount.path.as_ref(), mount.at, depth + 1)?;
                let step = |expression: &&'a Expression<'a>| Step {
                    module: mount.parent.module,
                    runs: Runs::Value(expression),
                    takes: Takes::Request,
                };
                found.extend(mount.steps.iter().map(step));
            }
            _ => {}
        }
        let here = self
            .found
            .uses
            .iter()
            .filter(|one| one.on == *router && one.at < at && covers(one.path.as_ref(), path));
        found.extend(here.flat_map(steps));
        Some(found)
    }
}

pub fn chains<'a>(project: &mut Project<'a>, sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let mut found = Found::default();
    for (module, source, _) in sources {
        for node in source.semantic.nodes().iter() {
            if let AstKind::CallExpression(call) = node.kind() {
                registration(*module, call, &mut found);
            }
        }
    }
    let mut mounts = Vec::new();
    for one in &mut found.uses {
        let mut kept = Vec::new();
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
        let is_mount = mounts.iter().any(|mount| mount.at == one.at && mount.parent == one.on);
        if !is_mount {
            one.steps = kept;
        }
    }
    let app = App { found, mounts };
    let mut chains = Vec::new();
    for route in &app.found.routes {
        let source = project.modules[route.on.module].clone();
        let unplaced = is_router(&source, &route.on.name) && !app.mounts.iter().any(|one| one.router == route.on);
        if unplaced {
            continue;
        }
        let Some(before) = app.before(&route.on, route.path.as_ref(), route.at, 0) else {
            continue;
        };
        let hooks = app.found.hooks.iter().filter(|hook| hook.on == route.on);
        let mut own = steps(route);
        let Some(main) = own.pop() else {
            continue;
        };
        let mut chain = Chain::of(main);
        if route.path.is_none() {
            chain.main.takes = Takes::Connection;
        }
        chain.gates = hooks.flat_map(steps).chain(before).chain(own).collect();
        chains.push(chain);
    }
    chains
}

pub fn function_of<'a>(expression: &'a Expression<'a>) -> Option<Function<'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
        Expression::FunctionExpression(function) => Some(Function::Declared(function)),
        _ => None,
    }
}
