//! Frameworks that find their entries by file, by export or by property name.
use super::servers::function_of;
use super::{Answer, Chain, Runs, Sources, Step, Takes};
use crate::typescript::value_flow::{Function, Module, Top, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

const VERBS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"];
const CONTEXTS: [&str; 2] = ["createContext", "createTRPCContext"];

fn exported<'a>(source: &Module<'a>, module: usize, name: &str, takes: Takes) -> Option<Step<'a>> {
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
        .filter_map(|one| one.as_expression())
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

fn by_file<'a>(sources: &Sources<'a>, chains: &mut Vec<Chain<'a>>) {
    let middleware = sources.iter().find_map(|(module, source, name)| {
        let name = name.strip_prefix("src/").unwrap_or(name);
        let is_one = matches!(name, "middleware.ts" | "middleware.js" | "proxy.ts" | "proxy.js");
        let step = is_one.then(|| {
            exported(source, *module, "middleware", Takes::Request)
                .or_else(|| exported(source, *module, "default", Takes::Request))
                .or_else(|| exported(source, *module, "proxy", Takes::Request))
        })??;
        Some((step, matchers(source)))
    });
    let hook = sources.iter().find_map(|(module, source, name)| {
        (name.ends_with("hooks.server.ts") || name.ends_with("hooks.server.js"))
            .then(|| exported(source, *module, "handle", Takes::Request))?
    });
    if let Some(step) = hook {
        chains.push(Chain::of(step));
    }
    for (module, source, name) in sources {
        if name.starts_with("supabase/functions/") {
            continue;
        }
        let file = name.rsplit('/').next().unwrap_or_default();
        if file.starts_with("+server.") {
            for verb in VERBS {
                let found = exported(source, *module, verb, Takes::Request);
                chains.extend(found.map(|step| {
                    let mut chain = chain_of(step);
                    chain.gates.splice(0..0, hook);
                    chain
                }));
            }
            continue;
        }
        let Some((path, answers)) = address(name) else {
            continue;
        };
        let names: &[&str] = match () {
            _ if file.starts_with("route.") => &VERBS,
            _ => &["default"],
        };
        for name in names {
            let Some(step) = exported(source, *module, name, Takes::Request) else {
                continue;
            };
            let mut chain = chain_of(step);
            if let Some((gate, matchers)) = &middleware
                && answers
                && matches_path(matchers, &path)
            {
                chain.gates.insert(0, *gate);
            }
            chains.push(chain);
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
            chains.extend(exported(source, module, &name, Takes::Caller).map(chain_of));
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

/// Functions that a server is given under a known property name.
fn by_property<'a>(module: usize, source: &Module<'a>, chains: &mut Vec<Chain<'a>>) {
    let step = |runs| Step {
        module,
        runs,
        takes: Takes::Request,
    };
    for node in source.semantic.nodes().iter() {
        let AstKind::ObjectProperty(found) = node.kind() else {
            continue;
        };
        let Some(function) = function_of(&found.value) else {
            continue;
        };
        let parent = source.semantic.nodes().parent_node(node.id());
        let chain = match key_name(&found.key).as_deref() {
            Some("context" | "createContext" | "authorize") => Chain {
                answer: Answer::User,
                ..Chain::of(step(Runs::Function(function)))
            },
            Some("fetch") if matches!(parent.kind(), AstKind::ObjectExpression(_)) => {
                let above = source.semantic.nodes().parent_node(parent.id());
                if !matches!(above.kind(), AstKind::ExportDefaultDeclaration(_)) {
                    continue;
                }
                Chain::of(step(Runs::Function(function)))
            }
            _ => continue,
        };
        chains.push(chain);
    }
}

pub fn chains<'a>(sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let mut chains = Vec::new();
    by_file(sources, &mut chains);
    for (module, source, _) in sources {
        actions(*module, source, &mut chains);
        by_property(*module, source, &mut chains);
        for name in CONTEXTS {
            let found = exported(source, *module, name, Takes::Request);
            chains.extend(found.map(|step| Chain {
                answer: Answer::User,
                ..Chain::of(step)
            }));
        }
    }
    chains
}
