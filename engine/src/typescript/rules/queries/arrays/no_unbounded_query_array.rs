//! `no-unbounded-query-array`: a runtime array expanded into an SQL `in` list or a multi-row insert with no
//! empty check, size check or chunking around it.
use super::bounds::{Evidence, checked_parts, is_chunked, is_runtime_array};
use super::elements::is_list_of_choices;
use super::sinks::{SinkKind, array_sinks};
use super::sources::chunks::const_init;
use super::sources::limited_lists::limited_parts;
use crate::typescript::rules::Context;
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;
use std::path::Path;

const RULE: &str = "no-unbounded-query-array";
const NAME_LENGTH: usize = 30;
const MAX_SOURCES: usize = 20;
const LIMIT: &str = "PostgreSQL takes at most 65,535 bound parameters in one statement, so the query works in tests and fails on a large account";
const EXCEPTION: &str =
    "An exception fits only an array that its callers bound, such as a request field with a maximum length.";

fn message(kind: SinkKind, name: &str) -> String {
    match kind {
        SinkKind::In => format!(
            "{name} goes into the query as one bound parameter per element: an empty array renders in (), a syntax error, and {LIMIT}. Return early when it is empty and send the whole array as one parameter (sql`id = any(${{ids}}::uuid[])`), or split it with the project's chunking helper. {EXCEPTION}"
        ),
        SinkKind::Insert => format!(
            "{name} is inserted as one multi-row statement that spends a bound parameter on every column of every row: an empty array fails, and {LIMIT}. Return early when it is empty and insert in chunks with the project's chunking helper (for (const rows of chunk(items, 1000))). {EXCEPTION}"
        ),
    }
}

fn choices_of(node: Node) -> Option<Vec<Node>> {
    let sides = match node.kind() {
        "ConditionalExpression" => [node.node("consequent"), node.node("alternate")],
        "LogicalExpression" => [
            node.node("left")
                .filter(|_| node.text("operator").as_deref() != Some("&&")),
            node.node("right"),
        ],
        _ => return None,
    };
    Some(sides.into_iter().flatten().collect())
}

struct Sink<'b, 'c, 'a, 's> {
    scope: &'b QueryScope<'c, 'a, 's>,
    path: &'b Path,
    call: Node<'s>,
}

impl<'s> Sink<'_, '_, '_, 's> {
    fn is_settled(&self, node: Node<'s>, evidence: Evidence) -> bool {
        let scopes = self.scope.module.scopes;
        is_identifier(Some(node), "undefined")
            || (node.is("Literal") && node.text("raw").as_deref() == Some("null"))
            || !is_runtime_array(scopes, node, evidence)
            || is_chunked(scopes, self.call)
            || is_list_of_choices(
                Module {
                    scopes,
                    path: self.path,
                    imported: false,
                },
                node,
            )
    }

    /// `sourcesBehind`: the lists that decide the size of this one, or `None` when nothing limits it.
    fn sources_behind(&self, node: Node<'s>, evidence: Evidence) -> Option<Vec<(Node<'s>, Evidence)>> {
        if let Some(choices) = choices_of(node) {
            return Some(choices.into_iter().map(|choice| (choice, evidence)).collect());
        }
        if self.is_settled(node, evidence) {
            return Some(Vec::new());
        }
        let init = Some(node)
            .filter(|node| node.is("Identifier"))
            .and_then(|name| const_init(self.scope.module.scopes, name));
        let parts = checked_parts(&self.scope.module, self.call, node)
            .or_else(|| limited_parts(self.scope, node))
            .or_else(|| choices_of(init?));
        parts.map(|parts| parts.into_iter().map(|part| (part, Evidence::Spread)).collect())
    }

    fn is_unbounded(&self, array: Node<'s>, kind: SinkKind) -> bool {
        let mut pending = vec![(
            array,
            if kind == SinkKind::In {
                Evidence::Value
            } else {
                Evidence::Rows
            },
        )];
        let mut at = 0;
        while at < pending.len() {
            let (node, evidence) = pending[at];
            at += 1;
            match self.sources_behind(unwrapped(node), evidence) {
                Some(behind) if pending.len() <= MAX_SOURCES => pending.extend(behind),
                _ => return true,
            }
        }
        false
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let scope = QueryScope::of(ModuleScope::of(view, scopes, context.file.text));
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        for (kind, array) in array_sinks(&scope, node) {
            if !(Sink {
                scope: &scope,
                path: Path::new(context.file.path),
                call: node,
            })
            .is_unbounded(array, kind)
            {
                continue;
            }
            let text = scope.module.source(unwrapped(array));
            let name = if text.encode_utf16().count() > NAME_LENGTH || text.contains('\n') {
                "this array"
            } else {
                text
            };
            found.push((array.start(), array.end(), message(kind, name)));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
