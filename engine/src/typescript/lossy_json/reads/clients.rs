//! HTTP clients of packages: which calls answer with JSON, and whether they were told how to read it.
use crate::typescript::lossy_json::project::{File, declared};
use crate::typescript::lossy_json::reads::raw::callee;
use crate::typescript::resolve::Modules;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind, PropertyKey};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

const LIBRARIES: [&str; 4] = ["axios", "ky", "got", "ofetch"];
const METHODS: [&str; 6] = ["get", "post", "put", "patch", "delete", "request"];
const OWN_READING: [&str; 5] = [
    "transformResponse",
    "adapter",
    "parseJson",
    "parseResponse",
    "responseType",
];

/// The clients that some file of the project gives a converter, by the file that makes them and their name.
static CONVERTING: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Mutex::default);

#[derive(Clone)]
struct Client {
    library: &'static str,
    /// The file that made it and its name there; the package's own instance has no file.
    key: (String, String),
    /// Its settings say how it reads an answer.
    set: bool,
}

fn library(source: &str) -> Option<&'static str> {
    LIBRARIES.iter().find(|known| **known == source).copied()
}

fn reads_itself(arguments: &[Argument]) -> bool {
    arguments.iter().any(|argument| match argument {
        Argument::ObjectExpression(options) => options.properties.iter().any(|each| match each {
            ObjectPropertyKind::ObjectProperty(property) => {
                matches!(&property.key, PropertyKey::StaticIdentifier(key)
                    if OWN_READING.contains(&key.name.as_str()))
            }
            ObjectPropertyKind::SpreadProperty(_) => false,
        }),
        _ => false,
    })
}

fn client(file: &File, name: &str) -> Option<Client> {
    if let Some((source, _)) = file.module.import(name)
        && let Some(library) = library(source)
    {
        return Some(Client {
            library,
            key: (String::new(), library.to_string()),
            set: false,
        });
    }
    let found = declared(file, name, &mut |file, found| {
        let Expression::CallExpression(made) = found.value()?.get_inner_expression() else {
            return None;
        };
        let ("create" | "extend", Some(Expression::Identifier(base))) = callee(made)? else {
            return None;
        };
        let library = library(file.module.import(&base.name)?.0)?;
        Some(Client {
            library,
            key: (file.module.path.to_string(), name.to_string()),
            set: reads_itself(&made.arguments),
        })
    });
    found.flatten()
}

pub fn is_client(file: &File, name: &str) -> bool {
    client(file, name).is_some()
}

fn converts(client: &Client) -> bool {
    let known = CONVERTING.lock().expect("lock");
    client.set || known.contains(&client.key)
}

/// The client that a chain such as `ky.get(url)` starts at.
fn start<'b>(expression: &'b Expression<'b>) -> Option<&'b str> {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => start(&member.object),
        Expression::CallExpression(call) => start(&call.callee),
        _ => None,
    }
}

/// `axios.get(...)`, whose answer holds in `data` what the server sent.
pub fn answers(file: &File, call: &CallExpression) -> bool {
    let Some((name, Some(Expression::Identifier(owner)))) = callee(call) else {
        return false;
    };
    let found = client(file, &owner.name).filter(|found| found.library == "axios");
    METHODS.contains(&name) && !reads_itself(&call.arguments) && found.is_some_and(|found| !converts(&found))
}

/// `ky.get(url).json()` and `got(url).json()`.
pub fn reads_json<'b>(file: &File<'b>, call: &'b CallExpression<'b>) -> bool {
    let Some(("json", Some(owner))) = callee(call) else {
        return false;
    };
    let Expression::CallExpression(request) = owner.get_inner_expression() else {
        return false;
    };
    let found = start(owner).and_then(|name| client(file, name));
    !reads_itself(&request.arguments) && found.is_some_and(|found| !converts(&found))
}

/// `ofetch<T>(url)`.
pub fn fetches(file: &File, call: &CallExpression) -> bool {
    let Some((name, None)) = callee(call) else {
        return false;
    };
    let found = file
        .module
        .import(name)
        .filter(|(source, _)| *source == "ofetch")
        .is_some()
        || client(file, name).is_some_and(|found| found.library == "ofetch" && !converts(&found));
    found && !reads_itself(&call.arguments)
}

/// The client that a registration such as `http.interceptors.response.use` is made on.
fn registered<'b>(target: &'b Expression<'b>) -> Option<&'b str> {
    let Expression::StaticMemberExpression(response) = target.get_inner_expression() else {
        return None;
    };
    let Expression::StaticMemberExpression(interceptors) = response.object.get_inner_expression() else {
        return None;
    };
    let named = response.property.name == "response" && interceptors.property.name == "interceptors";
    let Expression::Identifier(owner) = interceptors.object.get_inner_expression() else {
        return None;
    };
    named.then_some(owner.name.as_str())
}

/// `(response) => response`, or nothing: only errors are handled.
fn passes(file: &File, given: Option<&Argument>) -> bool {
    match given {
        None | Some(Argument::NullLiteral(_)) => true,
        Some(Argument::Identifier(name)) => name.name == "undefined",
        Some(Argument::ArrowFunctionExpression(arrow)) => arrow.get_expression().is_some_and(|body| {
            let parameter = arrow
                .params
                .items
                .first()
                .and_then(|each| each.pattern.get_binding_identifier());
            matches!(body.get_inner_expression(), Expression::Identifier(name)
                if parameter.is_some_and(|parameter| parameter.name == name.name) && file.nodes.symbol(name).is_some())
        }),
        _ => false,
    }
}

fn key_of(file: &File, name: &str) -> Option<(String, String)> {
    if let Some(found) = client(file, name) {
        return Some(found.key);
    }
    let (source, exported) = file.module.import(name)?;
    let path = Modules::shared().followed(source, Path::new(file.module.path))?;
    Some((path.to_string_lossy().into_owned(), exported.to_string()))
}

/// Notes the clients that `file` gives a converter.
pub fn note(file: &File) {
    let mut found = Vec::new();
    for (_, kind) in file.nodes.within(file.module.program.span) {
        match kind {
            AstKind::CallExpression(call) => {
                if let Some(("use", Some(target))) = callee(call)
                    && let Some(name) = registered(target)
                {
                    if !passes(file, call.arguments.first()) {
                        found.extend(key_of(file, name));
                    }
                    continue;
                }
                let handed = call.arguments.iter().filter_map(|argument| match argument {
                    Argument::Identifier(name) => Some(name.name.as_str()),
                    _ => None,
                });
                let package = callee(call).is_some_and(|(name, _)| {
                    let source = file.module.import(name).map(|(source, _)| source);
                    source.is_some_and(|source| !source.starts_with('.') && library(source).is_none())
                        && name.to_lowercase().contains("interceptor")
                });
                if package {
                    found.extend(handed.filter_map(|name| key_of(file, name)));
                }
            }
            AstKind::AssignmentExpression(assignment) => {
                let text = file.nodes.text(oxc_span::GetSpan::span(&assignment.left));
                if let Some((name, "defaults.transformResponse" | "defaults.adapter")) = text.split_once('.') {
                    found.extend(key_of(file, name));
                }
            }
            _ => {}
        }
    }
    CONVERTING.lock().expect("lock").extend(found);
}

pub fn forget() {
    CONVERTING.lock().expect("lock").clear();
}
