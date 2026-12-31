//! Sinks on the taint layer, and sinks that the parameters of their method reach: those wait for the whole run,
//! since a call anywhere that hands such a parameter a tainted value raises the finding to priority 1.
//! The sinks are those of `injection::PATTERNS`.
use super::calls::{self, Key, constructor, declared, key};
use super::derived::{Body, Derived, Waiting};
use super::flow::{Flow, Mode, Shared};
use super::injection::{self, Sink};
use super::lines;
use super::markup;
use super::origins;
use super::servlet;
use super::{Level, THIS, Value};
use crate::engine::finding::Finding;
use crate::engine::source::children;
use crate::java::helpers::arguments;
use crate::java::spotbugs::{Context, place};
use crate::java::types::expr::Call;
use std::collections::HashSet;
use tree_sitter::Node;

/// The bodies of a class: methods, constructors and initializers, each with its parameters and the method it is.
pub(super) fn bodies<'a>(
    context: &Context<'a>,
    own: &str,
    class: Node<'a>,
) -> Vec<(Node<'a>, Option<Node<'a>>, Option<Key>)> {
    let body = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"));
    let Some(body) = body else { return Vec::new() };
    let mut members = children(body);
    members.extend(
        children(body)
            .into_iter()
            .filter(|part| part.kind() == "enum_body_declarations")
            .flat_map(children),
    );
    let mut found = Vec::new();
    for member in members {
        match member.kind() {
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                let listed = if member.kind() == "compact_constructor_declaration" {
                    class
                } else {
                    member
                };
                let parameters = listed.child_by_field_name("parameters");
                found.extend(
                    member
                        .child_by_field_name("body")
                        .map(|body| (body, parameters, Some(declared(context, own, member)))),
                );
            }
            "static_initializer" => found.extend(
                children(member)
                    .into_iter()
                    .find(|part| part.kind() == "block")
                    .map(|block| (block, None, None)),
            ),
            "block" => found.push((member, None, None)),
            "field_declaration" => {
                let values = children(member)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                    .filter_map(|part| part.child_by_field_name("value"));
                found.extend(values.map(|value| (value, None, None)));
            }
            _ => {}
        }
    }
    found
}

/// The lambdas of a body, the body itself when it is one and those inside other lambdas too, but not those of
/// classes declared in it.
pub(super) fn lambdas(body: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if node.kind() == "class_body" {
            continue;
        }
        if node.kind() == "lambda_expression" {
            found.push(node);
        }
        pending.extend(children(node));
    }
    found
}

/// The sink calls of a body, outside its lambdas and classes.
fn sinks<'a>(context: &Context<'a>, own: &str, body: Node<'a>) -> Vec<(Node<'a>, Sink)> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "class_body" | "lambda_expression") && node != body {
            continue;
        }
        if matches!(
            node.kind(),
            "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation"
        ) {
            found.extend(
                injection::sinks(context, node, own)
                    .into_iter()
                    .filter(|sink| context.wants(&[sink.pattern]))
                    .map(|sink| (node, sink)),
            );
        }
        pending.extend(children(node));
    }
    found
}

/// The values a sink call takes.
fn handed(flow: &Flow, node: Node, call: Option<Call>) -> Vec<Value> {
    let given = arguments(node);
    match call {
        Some(call) => calls::handed(flow, &call, &given, |argument| flow.value(argument)),
        None => given.into_iter().map(|argument| flow.value(argument)).collect(),
    }
}

fn resolved(context: &Context, node: Node) -> Option<Call> {
    match node.kind() {
        "method_invocation" => context.resolver.resolve_call(node),
        "object_creation_expression" => context.resolver.resolve_constructor(node),
        _ => context.resolver.resolve_delegation(node),
    }
}

/// The value a method is called on: that of the object, or an unknown value that comes from `this` when the call names
/// no object.
fn receiver(flow: &Flow, node: Node) -> Value {
    match node.child_by_field_name("object") {
        Some(object) => flow.value(object),
        None => Value {
            level: Level::Unknown,
            params: THIS,
            tags: 0,
            made: false,
            markup: false,
        },
    }
}

/// Notes the methods of the run a body without sinks calls, so that it can be worked out at the end if one of
/// them has a finding that waits for its callers.
fn note(
    context: &Context,
    file: &str,
    own: &str,
    body: Node,
    parameters: Option<Node>,
    method: Option<Key>,
    derived: &Derived,
) {
    fn at(node: Node) -> (usize, usize, u16) {
        (node.start_byte(), node.end_byte(), node.kind_id())
    }

    let mut called = HashSet::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "class_body" | "lambda_expression") && node != body {
            continue;
        }
        let callee = match node.kind() {
            "method_invocation" => context.resolver.resolve_call(node).map(|call| (key(&call), call)),
            "object_creation_expression" | "explicit_constructor_invocation" => {
                resolved(context, node).map(|call| (constructor(&call), call))
            }
            _ => None,
        };
        if let Some((callee, call)) = callee
            && (context.classes.contains_key(&call.declaring) || context.project.sources.contains_key(&call.declaring))
        {
            called.insert(callee);
        }
        pending.extend(children(node));
    }
    if called.is_empty() {
        return;
    }
    let (Ok(mut bodies), Ok(mut callers)) = (derived.bodies.lock(), derived.callers.lock()) else {
        return;
    };
    bodies.push(Body {
        file: file.to_string(),
        own: own.to_string(),
        method,
        at: at(body),
        parameters: parameters.map(at),
    });
    for callee in called {
        callers.entry(callee).or_default().push(bodies.len() - 1);
    }
}

/// The methods a sink is in: an anonymous class's `new` runs in that class's constructor.
pub(super) fn places(context: &Context, node: Node) -> Vec<String> {
    let anonymous = children(node)
        .into_iter()
        .find(|part| part.kind() == "class_body")
        .and_then(|_| context.resolver.scope.names.get(&node.id()));
    match anonymous {
        Some(own) => vec![crate::java::spotbugs::names::anonymous(context, own, node)],
        None => place::methods(context, node),
    }
}

#[allow(clippy::too_many_arguments)]
fn check<'a>(
    shared: &Shared<'_, 'a>,
    file: &str,
    own: &str,
    body: Node<'a>,
    parameters: Option<Node<'a>>,
    method: Option<Key>,
    anonymous: bool,
    derived: &Derived,
    answers: &dyn Fn() -> bool,
) {
    let context = shared.context;
    let mut found = sinks(context, own, body);
    found.retain(|(_, sink)| sink.pattern != "XSS_SERVLET" || (answers() && !servlet::page(context, own)));
    found.retain(|(_, sink)| sink.pattern != "XSS_JSP_PRINT" || servlet::page(context, own));
    found.retain(|(node, sink)| !sink.markup || (shared.tagged() && !markup::harmless(context, *node, sink)));
    found.retain(|(node, sink)| sink.pattern != injection::CORS || !origins::allowed(context, *node));
    found.retain(|(node, sink)| sink.pattern != "SCALA_XSS_MVC_API" || origins::renders(context, *node));
    let writes_calls = context.resolver.index.source_level < 9 && context.wants(&[markup::PATTERN]) && shared.tagged();
    let joined = match writes_calls {
        true => markup::joined(context, body),
        false => Vec::new(),
    };
    if found.is_empty() && joined.is_empty() {
        if !anonymous && context.text(body).contains('(') {
            note(context, file, own, body, parameters, method, derived);
        }
        return;
    }
    let mut flow = Flow::new(shared, own, body, parameters, Mode::Report).run();
    let answers = !anonymous && context.wants(&["XSS_SERVLET"]) && !servlet::page(context, own) && answers();
    if !anonymous && let Ok(mut sites) = derived.sites.lock() {
        sites.extend(
            std::mem::take(&mut flow.sites)
                .into_iter()
                .map(|site| (method.clone(), site, answers)),
        );
    }
    let parts = joined
        .into_iter()
        .flat_map(|join| markup::appended(context, &flow, join));
    found.extend(parts.filter(|(node, sink)| !markup::harmless(context, *node, sink)));
    let mut seen = HashSet::new();
    for (node, sink) in found {
        if sink.header && !injection::header_named(context, node, sink.pattern) {
            continue;
        }
        if sink.markup && !receiver(&flow, node).markup {
            continue;
        }
        let values = match sink.appended {
            true => vec![flow.value(node)],
            false => handed(&flow, node, resolved(context, node)),
        };
        let open = |value: &Value| !value.plain() && !injection::cleaned(sink.pattern, value.tags);
        let mut deciding = sink
            .positions
            .iter()
            .rev()
            .filter_map(|position| values.get(*position))
            .find(|value| open(value))
            .copied();
        if deciding.is_none() && sink.receiver {
            deciding = Some(receiver(&flow, node)).filter(open);
        }
        let Some(value) = deciding else { continue };
        // A tainted value handed straight to a header makes no finding; one that reaches the method through a parameter
        // does. An open origin is reported either way.
        if sink.header && sink.pattern != injection::CORS && value.level == Level::Tainted && value.params & !THIS == 0
        {
            continue;
        }
        let params = value.params & !THIS;
        let level = if value.params & THIS != 0 || (params != 0 && method.is_none()) {
            value.level.max(Level::Unknown)
        } else {
            value.level
        };
        if level == Level::Safe && (params == 0 || method.is_none()) {
            continue;
        }
        let at = match sink.appended {
            true => lines::appended(context, node),
            false => lines::line(context, node),
        };
        if !seen.insert((sink.pattern, at, sink.named.clone(), level, params)) {
            continue;
        }
        for label in places(context, node) {
            let message = injection::message(sink.pattern, &sink.named, &label);
            let Some(finding) = context.finding_listed(
                sink.pattern,
                node,
                at,
                message,
                place::function(&label),
                vec![sink.named.clone()],
            ) else {
                continue;
            };
            match method.as_ref().filter(|_| params != 0 && level != Level::Tainted) {
                Some(method) => {
                    if let Ok(mut waiting) = derived.waiting.lock() {
                        waiting.push(Waiting {
                            method: method.clone(),
                            pattern: sink.pattern,
                            params,
                            level,
                            finding,
                        });
                    }
                }
                None => {
                    if let Some(priority) = injection::priority(sink.pattern, level) {
                        context.out.borrow_mut().push(Finding {
                            priority: Some(priority),
                            ..finding
                        });
                    }
                }
            }
        }
    }
}

/// Reports the injection sinks handed a value that is not safe, in the bodies and lambdas of the classes of a file.
pub fn injections<'a>(context: &Context<'a>, declared: &[Node<'a>], derived: &Derived) {
    if !context.wants(injection::PATTERNS) {
        return;
    }
    let shared = Shared::new(context);
    let file = declared
        .iter()
        .filter_map(|declaration| context.resolver.scope.names.get(&declaration.id()))
        .find(|name| context.project.sources.contains_key(*name));
    let Some(file) = file.cloned() else { return };
    for declaration in declared {
        let Some(own) = context.resolver.scope.names.get(&declaration.id()) else {
            continue;
        };
        let anonymous = matches!(declaration.kind(), "object_creation_expression" | "enum_constant");
        let gate = std::cell::OnceCell::new();
        let answers = || *gate.get_or_init(|| servlet::answers(context, *declaration));
        for (body, parameters, method) in bodies(context, own, *declaration) {
            if body.kind() != "lambda_expression" {
                check(
                    &shared, &file, own, body, parameters, method, anonymous, derived, &answers,
                );
            }
            for lambda in lambdas(body) {
                let (Some(inner), parameters) = (
                    lambda.child_by_field_name("body"),
                    lambda.child_by_field_name("parameters"),
                ) else {
                    continue;
                };
                check(
                    &shared, &file, own, inner, parameters, None, anonymous, derived, &answers,
                );
            }
        }
    }
}
