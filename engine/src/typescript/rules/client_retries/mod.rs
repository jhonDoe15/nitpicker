//! `no-nested-client-retry`: a model or AWS client call, retried by the client itself, inside a retry library's
//! callback or a retry loop that repeats the same failures. Ported from `rules/clients/retries/`.
mod built_clients;
mod client_requests;
mod failures;
mod outer_retries;
mod repeated_requests;
mod request_changes;

use super::Context;
use super::support::scope::Scopes;
use super::support::view::Node;
use super::writes::imports::{ImportedBinding, imported_bindings};
use built_clients::ClientKind;
use client_requests::ClientRequest;
use failures::service_failures::waits_for_resource;
use outer_retries::{Failures, OuterRetry};
use oxc_semantic::SymbolId;
use std::collections::HashMap;

const RULE: &str = "no-nested-client-retry";

pub struct File<'c, 'a, 'v> {
    pub scopes: &'c Scopes<'a, 'v>,
    pub bindings: HashMap<String, ImportedBinding>,
    pub source: &'c str,
    pub program: Node<'v>,
}

impl<'v> File<'_, '_, 'v> {
    pub fn variable(&self, name: Node<'v>) -> Option<SymbolId> {
        self.scopes.find_by_name(&name.name()?, name)
    }

    pub fn text(&self, node: Node) -> &str {
        self.source
            .get(node.start() as usize..node.end() as usize)
            .unwrap_or_default()
    }

    pub fn binding(&self, callee: Node) -> Option<&ImportedBinding> {
        callee
            .is("Identifier")
            .then(|| callee.name())
            .flatten()
            .and_then(|name| self.bindings.get(name.as_ref()))
    }
}

fn message(call: &str, outer: &str, kind: ClientKind) -> String {
    let (attempts, option, off) = match kind {
        ClientKind::Aws => ("at least three attempts", "maxAttempts", "maxAttempts: 1"),
        ClientKind::Model => ("two retries", "maxRetries", "maxRetries: 0"),
    };
    [
        format!("`{call}` already retries rate limits, server errors and lost connections by default"),
        format!("({attempts}), and {outer} repeats failures that are left after those, so a service that is"),
        "failing gets several times the requests. Let one layer retry: remove the outer retry and set".to_string(),
        format!("`{option}` on the client, which also honours the wait the service asks for, or build the"),
        format!("client with `{off}` when the outer retry has to stay."),
    ]
    .join(" ")
}

fn is_nested<'v>(file: &File<'_, '_, 'v>, call: Node<'v>, request: &ClientRequest, outer: &OuterRetry<'v>) -> bool {
    if outer.failures == Failures::Other
        || request_changes::reads_stream(file, call, outer.attempt)
        || !request_changes::sends_the_same_request(file, call, outer)
        || request_changes::sets_retries_later(file.program)
    {
        return false;
    }
    if outer.failures == Failures::All {
        return request.fails_only_in_service() && repeated_requests::does_only_request(call, outer);
    }
    request.kind == ClientKind::Model || !waits_for_resource(file, outer.whole)
}

fn finding<'v>(file: &File<'_, '_, 'v>, call: Node<'v>) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let request = client_requests::client_request(file, call)?;
    let outer = outer_retries::outer_retry(file, call)?;
    is_nested(file, call, &request, &outer).then(|| message(file.text(callee), &outer.label, request.kind))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let file = File {
        scopes,
        bindings: imported_bindings(view.program()),
        source: context.file.text,
        program: view.program(),
    };
    if !file
        .bindings
        .values()
        .any(|binding| built_clients::is_client_module(&binding.module))
    {
        return;
    }
    let calls = view.nodes().filter(|node| node.is("CallExpression"));
    let found: Vec<_> = calls
        .filter_map(|call| finding(&file, call).map(|message| (call.start(), call.end(), message)))
        .collect();
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
