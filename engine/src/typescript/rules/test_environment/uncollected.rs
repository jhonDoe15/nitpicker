//! `no-uncollected-tests`: the first top-level test call of a file the test runner never collects. The setting
//! `collected` says whether the project's own runner takes the file by its path; the caller is asked about the others,
//! which a nested runner may take or a collected test may import.
use crate::typescript::rules::Context;
use crate::typescript::rules::test_quality::runner_words::runner_word;
use crate::typescript::rules::test_quality::test_calls::is_test_function_chain;

const RULE: &str = "no-uncollected-tests";

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if context.setting(&format!("{RULE}.collected")) == Some("true") {
        return;
    }
    let first = view.program().nodes("body").into_iter().find(|statement| {
        let call = statement
            .node("expression")
            .filter(|expression| statement.is("ExpressionStatement") && expression.is("CallExpression"));
        call.and_then(|call| call.node("callee"))
            .is_some_and(is_test_function_chain)
    });
    let Some(first) = first else { return };
    let collect_it = runner_word(context, RULE, "collect-it");
    let message = format!(
        "This file defines tests but the test runner does not collect it, so they never run. {collect_it} An exception fits only when another test file runs it on purpose."
    );
    let runner = context.setting(&format!("{RULE}.runner")).unwrap_or("").to_string();
    let conditions = vec![("not-collected".to_string(), runner)];
    context.report_when(RULE, first.start(), Some(first.end()), message, conditions);
}
