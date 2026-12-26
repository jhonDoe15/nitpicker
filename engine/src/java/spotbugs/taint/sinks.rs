//! Sinks on the taint layer, and sinks that the parameters of their method reach: those wait for the whole run,
//! since a call anywhere that hands such a parameter a tainted value raises the finding to priority 1.
//! The sinks are those of FindSecBugs' path, SQL, command, LDAP, redirect, outgoing-request, XSS and response splitting
//! patterns (`injection.rs`).
use super::calls::{Key, constructor, declared, key};
use super::derived::{Body, Derived, Waiting};
use super::flow::{Flow, Mode, Shared};
use super::injection::{self, Sink};
use super::lines;
use super::servlet;
use super::{Level, THIS, Value};
use crate::engine::finding::Finding;
use crate::engine::source::{children, named_children};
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

/// The arguments of a call, a variable number of trailing ones merged into the array they become.
fn handed(flow: &Flow, node: Node, call: Option<Call>) -> Vec<Value> {
    let given: Vec<Node> = node
        .child_by_field_name("arguments")
        .map_or_default(named_children)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let mut values: Vec<Value> = given.iter().map(|argument| flow.value(*argument)).collect();
    let Some(call) = call else { return values };
    let count = call.method.parameters.len();
    let packed = call.method.varargs
        && count > 0
        && (values.len() != count || {
            let last = given.last().and_then(|last| flow.context().resolver.type_of(*last));
            !last.is_some_and(|kind| kind.fills_varargs())
        });
    if packed {
        let rest = values.split_off((count - 1).min(values.len()));
        values.push(rest.into_iter().fold(Value::SAFE, Value::merge));
    }
    values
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
        },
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

/// One body to check for sinks.
struct Checked<'c, 's, 'a> {
    shared: &'c Shared<'s, 'a>,
    derived: &'c Derived,
    /// The first class of the file that belongs to the run.
    file: &'c str,
    own: &'c str,
    body: Node<'a>,
    parameters: Option<Node<'a>>,
    method: Option<Key>,
    /// It belongs to an anonymous class or an enum constant.
    anonymous: bool,
    /// Whether the class writes the answer of a servlet.
    answers: &'c dyn Fn() -> bool,
}

impl<'a> Checked<'_, '_, 'a> {
    fn check(&self) {
        let context = self.shared.context;
        let mut found = sinks(context, self.own, self.body);
        found.retain(|(_, sink)| sink.pattern != "XSS_SERVLET" || (self.answers)());
        if found.is_empty() {
            if !self.anonymous && context.text(self.body).contains('(') {
                self.note();
            }
            return;
        }
        let mut flow = Flow::new(self.shared, self.own, self.body, self.parameters, Mode::Report).run();
        self.note_sites(std::mem::take(&mut flow.sites));
        let mut seen = HashSet::new();
        for (node, sink) in found {
            let at = lines::line(context, node);
            if let Some(value) = self.unsafe_value(&flow, node, &sink)
                && seen.insert((sink.pattern, at, sink.named.clone(), value.level, value.params))
            {
                self.report((node, at), &sink, value);
            }
        }
    }

    /// Notes the calls through which values reach other methods.
    fn note_sites(&self, sites: Vec<super::calls::Site>) {
        if self.anonymous {
            return;
        }
        let answers = self.shared.context.wants(&["XSS_SERVLET"]) && (self.answers)();
        if let Ok(mut known) = self.derived.sites.lock() {
            known.extend(sites.into_iter().map(|site| (self.method.clone(), site, answers)));
        }
    }

    /// The value that makes a call an open sink; `THIS` is taken out of its parameters.
    fn unsafe_value(&self, flow: &Flow, node: Node<'a>, sink: &Sink) -> Option<Value> {
        let context = self.shared.context;
        if sink.header && !injection::header_named(context, node) {
            return None;
        }
        let values = handed(flow, node, resolved(context, node));
        let guard = injection::guard(sink.pattern);
        let open = |value: &Value| *value != Value::SAFE && value.tags & guard == 0;
        let value = sink
            .positions
            .iter()
            .rev()
            .filter_map(|position| values.get(*position))
            .find(|value| open(value))
            .copied()
            .or_else(|| Some(receiver(flow, node)).filter(|value| sink.receiver && open(value)))?;
        let params = value.params & !THIS;
        // A tainted value handed straight to a header makes no finding; one that reaches the method through a
        // parameter does.
        if sink.header && value.level == Level::Tainted && params == 0 {
            return None;
        }
        let level = if value.params & THIS != 0 || (params != 0 && self.method.is_none()) {
            value.level.max(Level::Unknown)
        } else {
            value.level
        };
        let is_open = level != Level::Safe || (params != 0 && self.method.is_some());
        is_open.then_some(Value { level, params, ..value })
    }

    fn report(&self, (node, at): (Node<'a>, usize), sink: &Sink, value: Value) {
        for label in places(self.shared.context, node) {
            let finding = self.shared.context.finding_listed(
                sink.pattern,
                node,
                at,
                injection::message(sink.pattern, &sink.named),
                place::function(&label),
                vec![sink.named.clone()],
            );
            if let Some(finding) = finding {
                self.push(finding, sink.pattern, value);
            }
        }
    }

    /// Reports a finding, or keeps it until it is known what the method is handed.
    fn push(&self, finding: Finding, pattern: &'static str, value: Value) {
        let waits = value.params != 0 && value.level != Level::Tainted;
        if let Some(method) = self.method.as_ref().filter(|_| waits) {
            if let Ok(mut waiting) = self.derived.waiting.lock() {
                waiting.push(Waiting {
                    method: method.clone(),
                    pattern,
                    params: value.params,
                    level: value.level,
                    finding,
                });
            }
        } else if let Some(priority) = injection::priority(pattern, value.level) {
            self.shared.context.out.borrow_mut().push(Finding {
                priority: Some(priority),
                ..finding
            });
        }
    }

    /// Notes the methods of the run a body without sinks calls, so that it can be worked out at the end if one of
    /// them has a finding that waits for its callers.
    fn note(&self) {
        fn at(node: Node) -> (usize, usize, u16) {
            (node.start_byte(), node.end_byte(), node.kind_id())
        }

        let called = called_in(self.shared.context, self.body);
        if called.is_empty() {
            return;
        }
        let (Ok(mut bodies), Ok(mut callers)) = (self.derived.bodies.lock(), self.derived.callers.lock()) else {
            return;
        };
        bodies.push(Body {
            file: self.file.to_string(),
            own: self.own.to_string(),
            method: self.method.clone(),
            at: at(self.body),
            parameters: self.parameters.map(at),
        });
        for callee in called {
            callers.entry(callee).or_default().push(bodies.len() - 1);
        }
    }
}

/// The methods and constructors of the run a body calls.
fn called_in(context: &Context, body: Node) -> HashSet<Key> {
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
    called
}

/// Reports the injection sinks handed a value that is not safe, in the bodies and lambdas of the classes of a file.
pub fn injections<'a>(context: &Context<'a>, declared: &[Node<'a>], derived: &Derived) {
    if !context.wants(injection::PATTERNS) {
        return;
    }
    let named: Vec<(Node, &String)> = declared
        .iter()
        .filter_map(|declaration| Some((*declaration, context.resolver.scope.names.get(&declaration.id())?)))
        .collect();
    let Some((_, file)) = (named.iter()).find(|(_, name)| context.project.sources.contains_key(*name)) else {
        return;
    };
    let shared = Shared::new(context);
    for (declaration, own) in &named {
        let gate = std::cell::OnceCell::new();
        let answers = || *gate.get_or_init(|| servlet::answers(context, *declaration));
        for (body, parameters, method) in codes(context, own, *declaration) {
            let checked = Checked {
                shared: &shared,
                derived,
                file,
                own,
                body,
                parameters,
                method,
                anonymous: matches!(declaration.kind(), "object_creation_expression" | "enum_constant"),
                answers: &answers,
            };
            checked.check();
        }
    }
}

/// The bodies of a class, each followed by those of the lambdas inside.
fn codes<'a>(context: &Context<'a>, own: &str, class: Node<'a>) -> Vec<(Node<'a>, Option<Node<'a>>, Option<Key>)> {
    let mut codes = Vec::new();
    for (body, parameters, method) in bodies(context, own, class) {
        if body.kind() != "lambda_expression" {
            codes.push((body, parameters, method));
        }
        codes.extend(lambdas(body).into_iter().filter_map(|lambda| {
            let code = lambda.child_by_field_name("body")?;
            Some((code, lambda.child_by_field_name("parameters"), None))
        }));
    }
    codes
}
