//! MisformattedTestData: Error Prone 2.50.0 formats the Java source of a test helper's single literal argument with
//! google-java-format and reports the literal when the result differs. The engine has no port of that formatter, so it
//! leaves each file with such a call to Error Prone; a file without one cannot have a row.
use super::Context;
use super::call_match::instance_on_exact_class;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::named_children;
use tree_sitter::Node;

const CHECK: &str = "MisformattedTestData";
const CALLS: &[(&str, &str)] = &[
    ("addSourceLines", "com.google.errorprone.CompilationTestHelper"),
    ("addInputLines", "com.google.errorprone.BugCheckerRefactoringTestHelper"),
    (
        "addOutputLines",
        "com.google.errorprone.BugCheckerRefactoringTestHelper.ExpectOutput",
    ),
];

/// A string literal, or string literals joined by `+`, which javac's parser folds into one literal.
fn literal(node: Node) -> bool {
    match node.kind() {
        "string_literal" => true,
        "binary_expression" => {
            let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
            let (left, right) = (node.child_by_field_name("left"), node.child_by_field_name("right"));
            operator == Some("+") && left.is_some_and(literal) && right.is_some_and(literal)
        }
        _ => false,
    }
}

pub fn misformatted_test_data(context: &Context, call: Node) {
    if call.tag() != "method_invocation" || context.resolver.index.source_level < 15 {
        return;
    }
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return;
    };
    let Some((_, owner)) = CALLS.iter().find(|(method, _)| *method == name) else {
        return;
    };
    let arguments: Vec<Node> = call
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
        .collect();
    if arguments.len() != 2 || !literal(arguments[1]) {
        return;
    }
    if context.resolver.resolve_call(call).is_none() || instance_on_exact_class(context, call, owner, &[name]) {
        context.hand_back(CHECK, call);
    }
}
