//! `no-throw`: every `throw` statement; expected failures are returned as discriminated unions.
use crate::typescript::rules::Context;
use oxc_ast::AstKind;
use oxc_span::GetSpan;

const RULE: &str = "no-throw";
const MESSAGE: &str =
    "Return a discriminated-union failure result (for example { kind: \"failed\", reason }) instead of throwing.";

pub fn check(context: &mut Context) {
    let spans: Vec<_> = context
        .semantic
        .nodes()
        .iter()
        .filter(|node| matches!(node.kind(), AstKind::ThrowStatement(_)))
        .map(|node| node.kind().span())
        .collect();
    for span in spans {
        context.report_range(RULE, span.start, Some(span.end), MESSAGE.to_string());
    }
}
