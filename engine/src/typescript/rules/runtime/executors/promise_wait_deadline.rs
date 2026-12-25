//! `promise-wait-deadline`: a `new Promise` that waits only on network stream or socket events with no deadline.
//! Ported from `promise-wait-deadline.mts`, without the type checker.
use super::nodes::{any_inside, is_function_expression};
use super::sources::{Kind, PromiseExecutor, Source, is_listener_call, member_name, promise_executor, short_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const RULE: &str = "promise-wait-deadline";
const MESSAGE: &str = "Add a deadline to this wait, such as a timer that rejects, `AbortSignal.timeout(ms)` passed as `signal`, or the socket's `setTimeout` with a `'timeout'` listener that destroys it: the promise settles only from events on `{{receiver}}`, a network stream or socket, so a peer that stops sending keeps it pending forever. This is a design note for review and does not fail the change.";
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];

static NETWORK_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:socket|sock|tlsSocket|ws|webSocket|websocket|conn|connection|req|request|res|response|upstream)$")
        .expect("network name")
});
static DEADLINE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)signal|timeout|deadline|^race$").expect("deadline name"));

fn last_name(node: Node) -> Option<String> {
    if node.is("Identifier") {
        node.name().map(|name| name.into_owned())
    } else {
        member_name(node)
    }
}

/// `emitterOf`: the object a chain of listener calls starts from.
fn emitter_of<'v>(call: Node<'v>) -> Option<Node<'v>> {
    let mut last = call.node("callee")?.node("object")?;
    let mut receiver = last;
    while is_listener_call(receiver) {
        let Some(next) = receiver.node("callee").and_then(|callee| callee.node("object")) else {
            break;
        };
        last = next;
        receiver = next;
    }
    Some(last)
}

fn listener_of<'a, 'v>(listeners: &[&'a Source<'v>], identifier: Node<'v>) -> Option<&'a Source<'v>> {
    listeners.iter().copied().find(|listener| {
        listener.call.nodes("arguments").into_iter().any(|argument| {
            argument == identifier || (is_function_expression(Some(argument)) && argument.contains(identifier))
        })
    })
}

/// `waitedListeners`: the listener each settling reference is in, when every one is in a listener.
fn waited_listeners<'a, 'v>(found: &'a PromiseExecutor<'v>) -> Vec<&'a Source<'v>> {
    let listeners: Vec<&Source> = found
        .sources
        .iter()
        .filter(|source| matches!(source.kind, Kind::Listener(_)))
        .collect();
    let settles: Vec<Node> = found
        .settlers
        .iter()
        .flat_map(|settler| settler.references.iter().copied())
        .collect();
    let used: Vec<Option<&Source>> = settles
        .iter()
        .map(|identifier| listener_of(&listeners, *identifier))
        .collect();
    let waited: Vec<&Source> = used.iter().flatten().copied().collect();
    if settles.is_empty() || waited.len() < used.len() {
        Vec::new()
    } else {
        waited
    }
}

fn has_deadline<'v>(construction: Node<'v>, cache: &mut HashMap<u32, bool>) -> bool {
    let scope = construction
        .ancestors()
        .find(|ancestor| FUNCTIONS.contains(&ancestor.kind()))
        .unwrap_or_else(|| construction.view.program());
    *cache.entry(scope.index).or_insert_with(|| {
        any_inside(scope, true, |node| {
            let named = node.is("Identifier") && node.name().is_some_and(|name| DEADLINE_NAME.is_match(&name));
            named
                || (node.is("Literal")
                    && matches!(node.get("value"), Value::Text(..))
                    && node.text("value").as_deref() == Some("timeout"))
        })
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    forget_references();
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut cache = HashMap::new();
    for construction in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(found) = promise_executor(env, construction).filter(|found| found.rejects) else {
            continue;
        };
        let used = waited_listeners(&found);
        let Some(first) = used.first() else { continue };
        let network = used.iter().all(|source| {
            emitter_of(source.call)
                .and_then(last_name)
                .is_some_and(|name| NETWORK_NAME.is_match(&name))
        });
        if !network || has_deadline(construction, &mut cache) {
            continue;
        }
        let receiver = emitter_of(first.call)
            .map(|emitter| short_text(env.source, emitter))
            .unwrap_or_default();
        context.report_range(
            RULE,
            first.call.start(),
            Some(first.call.end()),
            MESSAGE.replace("{{receiver}}", &receiver),
        );
    }
}
