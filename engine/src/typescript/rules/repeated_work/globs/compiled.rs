//! `no-pattern-compiled-in-loop`: the same glob compiled again on every pass of a loop or callback. Ported from
//! `no-pattern-compiled-in-loop.mts`.
use super::guards::compiled_each_pass;
use super::pattern_call;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::{innermost_repeat, invariant_in};
use crate::typescript::rules::repeated_work::text_of;

const RULE: &str = "no-pattern-compiled-in-loop";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view
        .nodes()
        .filter(|node| node.is("CallExpression") || node.is("NewExpression"))
    {
        let Some(compiled) = pattern_call(scopes, text, call) else {
            continue;
        };
        let Some(repeat) = innermost_repeat(call) else { continue };
        if invariant_in(scopes, compiled.pattern, repeat.node)
            && compiled_each_pass(scopes, call, compiled.pattern, repeat)
        {
            let message = format!(
                "`{}` compiles the pattern `{}` again on every pass of this loop or callback, although the pattern \
                 does not change \
                 inside it. Compile it once before the loop and reuse the matcher (`picomatch(pattern)`, `new Minimatch(pattern)`, \
                 `micromatch.matcher(pattern)`), or test a cheap condition first (a prefix or suffix check) so the matcher runs on few \
                 elements.",
                compiled.name,
                text_of(text, compiled.pattern)
            );
            found.push((call, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
