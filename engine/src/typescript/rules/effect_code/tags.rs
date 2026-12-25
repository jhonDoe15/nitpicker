//! `effect-no-manual-error-tag` and `effect-no-manual-tag-comparison`: a `_tag` compared with a literal or switched
//! on, reported by the first rule inside the handler of an `Effect` catch call and by the second everywhere else.
use super::{effect_program, is_tag_read, static_callee};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const ERROR_TAG: &str = "effect-no-manual-error-tag";
const TAG_COMPARISON: &str = "effect-no-manual-tag-comparison";
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const FUNCTIONS: [&str; 2] = ["ArrowFunctionExpression", "FunctionExpression"];
const CATCH_METHODS: [&str; 5] = ["catch", "catchAll", "catchIf", "catchSome", "catchAllDefect"];
const COMPARISON_MESSAGE: &str = "Testing `_tag` by hand skips the exhaustiveness check. Match on the tag with `Match.value(x).pipe(Match.tag(\"A\", ...), Match.exhaustive)`, test one tag with `Predicate.isTagged(x, \"A\")`, or use the `$match` / `$is` helpers of a `Data.taggedEnum`. An exception fits only for data that does not come from Effect.";

fn error_tag_message(method: &str) -> String {
    format!(
        "This `Effect.{method}` handler tests the error `_tag` by hand. Recover from one tagged error with `Effect.catchTag(\"Tag\", ...)` or from several with `Effect.catchTags({{ ... }})`, so the handled errors leave the error type and the rest keep flowing."
    )
}

fn is_literal_text(node: Node) -> bool {
    (node.is("Literal") && node.text("value").is_some() && !node.has("regex") && !node.has("bigint"))
        || (node.is("TemplateLiteral") && node.nodes("expressions").is_empty())
}

fn compares_tag(left: Node, right: Node) -> bool {
    (is_tag_read(left) && is_literal_text(right)) || (is_tag_read(right) && is_literal_text(left))
}

fn is_tag_check(node: Node) -> bool {
    if node.is("SwitchStatement") {
        return node.node("discriminant").is_some_and(is_tag_read);
    }
    let Some((left, right)) = node.node("left").zip(node.node("right")) else {
        return false;
    };
    node.is("BinaryExpression")
        && node
            .text("operator")
            .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
        && compares_tag(left, right)
}

fn is_effect_catch(call: Node) -> bool {
    static_callee(call).is_some_and(|(owner, method)| owner == "Effect" && CATCH_METHODS.contains(&method.as_ref()))
}

/// `catchHandlerOf`: the closest `Effect` catch call that the check sits in a function argument of.
fn catch_handler_of(check: Node) -> Option<Node> {
    let chain: Vec<Node> = std::iter::once(check).chain(check.ancestors()).collect();
    chain
        .iter()
        .copied()
        .filter(|node| node.is("CallExpression"))
        .find(|call| {
            is_effect_catch(*call)
                && call
                    .list("arguments")
                    .into_iter()
                    .flatten()
                    .any(|argument| FUNCTIONS.contains(&argument.kind()) && chain.contains(&argument))
        })
}

fn checks<'s>(program: Node<'s>) -> impl Iterator<Item = Node<'s>> {
    program.subtree().filter(|node| is_tag_check(*node))
}

pub fn no_manual_error_tag(context: &mut Context) {
    let Some(program) = effect_program(context, ERROR_TAG) else {
        return;
    };
    let mut found = Vec::new();
    for check in checks(program) {
        if let Some((_, method)) = catch_handler_of(check).and_then(static_callee) {
            found.push((check.start(), check.end(), error_tag_message(&method)));
        }
    }
    for (start, end, message) in found {
        context.report_range(ERROR_TAG, start, Some(end), message);
    }
}

pub fn no_manual_tag_comparison(context: &mut Context) {
    let Some(program) = effect_program(context, TAG_COMPARISON) else {
        return;
    };
    let found: Vec<(u32, u32)> = checks(program)
        .filter(|check| catch_handler_of(*check).is_none())
        .map(|check| (check.start(), check.end()))
        .collect();
    for (start, end) in found {
        context.report_range(TAG_COMPARISON, start, Some(end), COMPARISON_MESSAGE.to_string());
    }
}
