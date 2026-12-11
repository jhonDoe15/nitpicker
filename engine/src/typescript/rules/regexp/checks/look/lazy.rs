//! no-useless-lazy: a lazy quantifier with a constant count, or one whose element never starts with what follows it.
use crate::typescript::rules::regexp::analysis::matches_backward;
use crate::typescript::rules::regexp::ast::Id;
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/no-useless-lazy";

pub fn check(run: &mut Run, id: Id) {
    if !run.wants(RULE) {
        return;
    }
    let node = run.pattern.node(id).clone();
    if node.greedy {
        return;
    }
    let lazy = (node.end - 1, node.end);
    if node.min == node.max {
        run.report(RULE, lazy, "Unexpected non-greedy constant quantifier.".to_string());
        return;
    }
    let backward = matches_backward(run.pattern, id);
    let first = run.analysis.first_consumed(node.children[0], backward);
    if first.empty() {
        return;
    }
    let after = run.analysis.first_char_after(id, backward);
    if first.char.is_disjoint_with(&after.char) {
        let message = "Unexpected non-greedy constant quantifier. The quantifier is effectively possessive, so \
        it doesn't matter whether it is greedy or not.";
        run.report(RULE, lazy, message.to_string());
    }
}
