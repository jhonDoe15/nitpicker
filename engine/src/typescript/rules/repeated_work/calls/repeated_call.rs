//! `no-repeated-call`: a costly call tested and then made again to use its result, and recursion that repeats a
//! sub-result. Ported from `no-repeated-call.mts`.
use super::Tokens;
use super::recursion::repeated_recursion;
use super::tested::tested_then_used;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::is_function;
use crate::typescript::rules::repeated_work::text_of;

const RULE: &str = "no-repeated-call";
const USES: &[&str] = &["LogicalExpression", "ConditionalExpression", "IfStatement"];

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let tokens = Tokens::of(context.file.path, text);
    let mut found = Vec::new();
    for node in view.nodes() {
        if USES.contains(&node.kind()) {
            if let Some((_, second)) = tested_then_used(scopes, &tokens, node) {
                let call = text_of(text, second);
                let message = format!(
                    "`{call}` runs twice: once to test the result and once more to use it, with nothing in between \
                     that could change the \
                     answer. Keep the first result in a local and use that (`const found = {call}; if (found !== undefined) ...`)."
                );
                found.push((second, message));
            }
        } else if is_function(node)
            && let Some((_, second)) = repeated_recursion(scopes, &tokens, node)
        {
            let call = text_of(text, second);
            let name = second.node("callee").map_or("", |callee| text_of(text, callee));
            let message = format!(
                "`{call}` is called twice with the same arguments in one run of `{name}`, so every level of the \
                     recursion doubles the \
                     work and the cost grows exponentially with depth. Call it once and keep the result, or remember \
                     the answers per argument in a `Map`."
            );
            found.push((second, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
