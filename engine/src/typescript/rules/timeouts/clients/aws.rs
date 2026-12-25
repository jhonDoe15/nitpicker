//! `aws-handlers.mts`: what the `requestHandler` of an AWS SDK client says about a request timeout.
use super::options::{State, either, options_of};
use crate::behaviours::{Answer, declares_any_of, for_dependency_of, for_source};
use crate::typescript::rules::database::modules::{ModuleScope, callee_label, constructed_name};
use crate::typescript::rules::security_values::resolved_value;
use crate::typescript::rules::support::view::Node;
use serde::Deserialize;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Http2Clients {
    clients: Vec<String>,
}

/// The clients whose own handler is `NodeHttp2Handler`, which ends a request at `requestTimeout` in every version.
static HTTP2_CLIENTS: LazyLock<Http2Clients> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../shared/library-behaviours/aws-http2-clients.json"
    ))
    .expect("aws-http2-clients.json is valid")
});
static BROWSER_FRAMEWORKS: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../shared/library-behaviours/browser-frameworks.json"
    ))
    .expect("browser-frameworks.json is valid")
});

const NODE_HANDLER: &str = "NodeHttpHandler";
const HANDLER_PACKAGE: &str = "@smithy/node-http-handler";
const HANDLERS: [&str; 3] = [NODE_HANDLER, "NodeHttp2Handler", "FetchHttpHandler"];
const ONLY_WARNS: &str = "smithy/request-timeout-only-warns";

fn request_timeout_state<'s>(
    scope: &ModuleScope<'_, '_, 's>,
    node: Option<Node<'s>>,
    warns_only: impl FnOnce() -> bool,
) -> State {
    let Some(options) = options_of(scope.scopes, node) else {
        return State::Unknown;
    };
    let request = options.key_state("requestTimeout");
    let socket = options.key_state("socketTimeout");
    let limited = request != State::Set
        || socket != State::Missing
        || options.key_state("throwOnRequestTimeout") != State::Missing;
    if !limited && warns_only() {
        State::LogsOnly
    } else {
        either(&[request, socket])
    }
}

/// The browser build of a client uses `FetchHttpHandler`, which ends a request at `requestTimeout`.
fn uses_browser_handler(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "tsx" || extension == "jsx")
        || declares_any_of(path, &BROWSER_FRAMEWORKS)
}

fn is_imported_node_handler(scope: &ModuleScope, label: &str) -> bool {
    let mut names = label.split('.');
    let Some(binding) = names.next().and_then(|owner| scope.binding(owner)) else {
        return false;
    };
    let name = if binding.imported.as_deref() == Some("*") {
        names.next()
    } else {
        binding.imported.as_deref()
    };
    binding.source == HANDLER_PACKAGE && name == Some(NODE_HANDLER)
}

fn handler_state<'s>(scope: &ModuleScope<'_, '_, 's>, path: &Path, client: &str, node: Node<'s>) -> State {
    let Some(value) = resolved_value(scope.scopes, Some(node)) else {
        return State::Unknown;
    };
    if value.is("ObjectExpression") {
        let ends_request = || HTTP2_CLIENTS.clients.iter().any(|http2| http2 == client) || uses_browser_handler(path);
        return request_timeout_state(scope, Some(value), || {
            !ends_request() && for_dependency_of(client, ONLY_WARNS, path) == Answer::Holds
        });
    }
    let handler = |name: Option<String>| name.is_some_and(|name| HANDLERS.contains(&name.as_str()));
    let label = callee_label(value).filter(|_| value.is("NewExpression") || value.is("CallExpression"));
    let created = value.is("CallExpression")
        && handler(
            label
                .as_deref()
                .map(|label| label.split('.').next().unwrap_or_default().to_string()),
        )
        && constructed_name(value).as_deref() == Some("create");
    if !((value.is("NewExpression") && handler(constructed_name(value))) || created) {
        return State::Unknown;
    }
    let arguments = value.list("arguments");
    if arguments.is_empty() {
        return State::Missing;
    }
    let warns_only =
        || is_imported_node_handler(scope, &label.unwrap_or_default()) && for_source(ONLY_WARNS, path) == Answer::Holds;
    request_timeout_state(scope, arguments[0], warns_only)
}

pub fn aws_state<'s>(scope: &ModuleScope<'_, '_, 's>, path: &Path, client: &str, config: Option<Node<'s>>) -> State {
    if config.is_none() {
        return State::Missing;
    }
    let Some(options) = options_of(scope.scopes, config) else {
        return State::Unknown;
    };
    options.nested_state("requestHandler", |_, node| handler_state(scope, path, client, node))
}
