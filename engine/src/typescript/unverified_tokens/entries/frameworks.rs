//! Frameworks that find their entries by file, by export or by property name.
use super::{Answer, Chain, Runs, Sources, Step, Takes};
use crate::typescript::value_flow::{Function, Module, Top, function_of, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_semantic::AstNode;

const VERBS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"];
const CONTEXTS: [&str; 2] = ["createContext", "createTRPCContext"];

fn exported<'a>((module, source): (usize, &Module<'a>), name: &str, takes: Takes) -> Option<Step<'a>> {
    let local = source.exported_names().find(|(exported, _)| *exported == name)?.1;
    let runs = match source.tops.get(local)? {
        Top::Function(function) => Runs::Function(Function::Declared(function)),
        Top::Variable(declarator) => {
            let init = declarator.init.as_ref()?;
            function_of(init).map_or(Runs::Value(init), Runs::Function)
        }
        Top::Expression(expression) => Runs::Value(expression),
        Top::Class(_) => return None,
    };
    Some(Step { module, runs, takes })
}

fn property<'a>(object: &'a ObjectExpression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) if key_name(&property.key).as_deref() == Some(name) => {
            Some(&property.value)
        }
        _ => None,
    })
}

/// The wrapper around an exported handler that is not a function itself.
fn wrapped<'a>(expression: &'a Expression<'a>) -> Option<(Function<'a>, &'a Expression<'a>)> {
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return None;
    };
    let function = call
        .arguments
        .iter()
        .filter_map(oxc_ast::ast::Argument::as_expression)
        .find_map(function_of)?;
    Some((function, &call.callee))
}

fn chain_of<'a>(step: Step<'a>) -> Chain<'a> {
    let mut chain = Chain::of(step);
    if let Runs::Value(expression) = step.runs
        && let Some((function, wrapper)) = wrapped(expression)
    {
        chain.gates.push(Step {
            runs: Runs::Value(wrapper),
            ..step
        });
        chain.main.runs = Runs::Function(function);
    }
    chain
}

/// Whether a `/((?!a|b).*)` matcher leaves the path out.
fn excluded(matcher: &str, path: &str) -> bool {
    let Some((_, rest)) = matcher.split_once("(?!") else {
        return false;
    };
    let names = rest.split(')').next().unwrap_or_default();
    let path = path.trim_start_matches('/');
    names.split('|').any(|name| path.starts_with(name))
}

fn matches_path(matchers: &[String], path: &str) -> bool {
    matchers.is_empty()
        || matchers.iter().any(|matcher| {
            if excluded(matcher, path) {
                return false;
            }
            let prefix = matcher
                .split([':', '('])
                .next()
                .unwrap_or_default()
                .trim_end_matches('/');
            path.strip_prefix(prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
}

fn matchers(source: &Module) -> Vec<String> {
    let Some(Top::Variable(declarator)) = source.tops.get("config") else {
        return Vec::new();
    };
    let Some(Expression::ObjectExpression(object)) = &declarator.init else {
        return Vec::new();
    };
    match property(object, "matcher") {
        Some(Expression::StringLiteral(text)) => text.value.as_str().map(String::from).into_iter().collect(),
        Some(Expression::ArrayExpression(list)) => list
            .elements
            .iter()
            .filter_map(|one| match one.as_expression() {
                Some(Expression::StringLiteral(text)) => text.value.as_str().map(String::from),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The address a Next.js route file answers.
fn address(name: &str) -> Option<(String, bool)> {
    let name = name.strip_prefix("src/").unwrap_or(name);
    let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
    let stem = file.split('.').next().unwrap_or_default();
    if let Some(rest) = folder.strip_prefix("app").filter(|_| matches!(stem, "route" | "page")) {
        let parts = rest.split('/').filter(|part| !part.starts_with('('));
        return Some((parts.collect::<Vec<_>>().join("/"), stem == "route"));
    }
    let path = name.strip_prefix("pages/api/")?;
    Some((
        format!("/api/{}", path.rsplit_once('.').map_or(path, |(path, _)| path)),
        true,
    ))
}

/// The middleware of a Next.js project, and the paths it is limited to.
fn middleware<'a>(sources: &Sources<'a>) -> Option<(Step<'a>, Vec<String>)> {
    sources.iter().find_map(|(module, source, name)| {
        let name = name.strip_prefix("src/").unwrap_or(name);
        if !matches!(name, "middleware.ts" | "middleware.js" | "proxy.ts" | "proxy.js") {
            return None;
        }
        let at = (*module, &**source);
        let step = ["middleware", "default", "proxy"]
            .into_iter()
            .find_map(|export| exported(at, export, Takes::Request))?;
        Some((step, matchers(source)))
    })
}

/// The `handle` hook of a SvelteKit server.
fn hook<'a>(sources: &Sources<'a>) -> Option<Step<'a>> {
    sources.iter().find_map(|(module, source, name)| {
        (name.ends_with("hooks.server.ts") || name.ends_with("hooks.server.js"))
            .then(|| exported((*module, &**source), "handle", Takes::Request))?
    })
}

fn server_file<'a>(at: (usize, &Module<'a>), hook: Option<Step<'a>>, chains: &mut Vec<Chain<'a>>) {
    let found = VERBS.iter().filter_map(|verb| exported(at, verb, Takes::Request));
    chains.extend(found.map(|step| {
        let mut chain = chain_of(step);
        chain.gates.splice(0..0, hook);
        chain
    }));
}

/// A route or a page of Next.js, with the middleware when it runs before it.
fn route_file<'a>(
    at: (usize, &Module<'a>),
    name: &str,
    middleware: Option<&(Step<'a>, Vec<String>)>,
) -> Vec<Chain<'a>> {
    let Some((path, answers)) = address(name) else {
        return Vec::new();
    };
    let file = name.rsplit('/').next().unwrap_or_default();
    let names: &[&str] = if file.starts_with("route.") {
        &VERBS
    } else {
        &["default"]
    };
    let gate = middleware.filter(|(_, matchers)| answers && matches_path(matchers, &path));
    let found = names.iter().filter_map(|name| exported(at, name, Takes::Request));
    let chained = found.map(|step| {
        let mut chain = chain_of(step);
        chain.gates.splice(0..0, gate.map(|(gate, _)| *gate));
        chain
    });
    chained.collect()
}

fn by_file<'a>(sources: &Sources<'a>, chains: &mut Vec<Chain<'a>>) {
    let middleware = middleware(sources);
    let hook = hook(sources);
    if let Some(step) = hook {
        chains.push(Chain::of(step));
    }
    for (module, source, name) in sources {
        if name.starts_with("supabase/functions/") {
            continue;
        }
        let at = (*module, &**source);
        if name.rsplit('/').next().unwrap_or_default().starts_with("+server.") {
            server_file(at, hook, chains);
        } else {
            chains.extend(route_file(at, name, middleware.as_ref()));
        }
    }
}

fn actions<'a>(module: usize, source: &Module<'a>, chains: &mut Vec<Chain<'a>>) {
    let says =
        |directives: &[oxc_ast::ast::Directive]| directives.iter().any(|one| one.directive.as_str() == "use server");
    let step = |runs| Step {
        module,
        runs,
        takes: Takes::Caller,
    };
    if says(&source.program.directives) {
        let names: Vec<String> = source.exported_names().map(|(name, _)| name.to_string()).collect();
        for name in names {
            chains.extend(exported((module, source), &name, Takes::Caller).map(chain_of));
        }
        return;
    }
    for node in source.semantic.nodes().iter() {
        let function = match node.kind() {
            AstKind::Function(function) => Function::Declared(function),
            AstKind::ArrowFunctionExpression(arrow) => Function::Arrow(arrow),
            _ => continue,
        };
        if function.body().is_some_and(|body| says(&body.directives)) {
            chains.push(Chain::of(step(Runs::Function(function))));
        }
    }
}

/// The chain of a function that a server is given under a known property name.
fn known_property<'a>(source: &Module<'a>, node: &AstNode<'a>, module: usize) -> Option<Chain<'a>> {
    let AstKind::ObjectProperty(found) = node.kind() else {
        return None;
    };
    let function = function_of(&found.value)?;
    let chain = Chain::of(Step {
        module,
        runs: Runs::Function(function),
        takes: Takes::Request,
    });
    let nodes = source.semantic.nodes();
    let parent = nodes.parent_node(node.id());
    match key_name(&found.key).as_deref() {
        Some("context" | "createContext" | "authorize") => Some(Chain {
            answer: Answer::User,
            ..chain
        }),
        Some("fetch") if matches!(parent.kind(), AstKind::ObjectExpression(_)) => {
            let above = nodes.parent_node(parent.id()).kind();
            matches!(above, AstKind::ExportDefaultDeclaration(_)).then_some(chain)
        }
        _ => None,
    }
}

fn by_property<'a>(module: usize, source: &Module<'a>, chains: &mut Vec<Chain<'a>>) {
    let nodes = source.semantic.nodes().iter();
    chains.extend(nodes.filter_map(|node| known_property(source, node, module)));
}

pub fn chains<'a>(sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let mut chains = Vec::new();
    by_file(sources, &mut chains);
    for (module, source, _) in sources {
        actions(*module, source, &mut chains);
        by_property(*module, source, &mut chains);
        for name in CONTEXTS {
            let found = exported((*module, &**source), name, Takes::Request);
            chains.extend(found.map(|step| Chain {
                answer: Answer::User,
                ..Chain::of(step)
            }));
        }
    }
    chains
}
