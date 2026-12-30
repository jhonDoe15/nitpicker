//! Partial assertions written with `assert` or a chai `expect(...)` chain.
use super::{is_expect_call, is_fragment_pattern, is_text_argument, member_links};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::property_name;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict {
    PartialOutput,
    PartialMatcher,
}

pub type IsArray<'f, 's> = dyn Fn(Option<Node<'s>>) -> bool + 'f;

const ASSERT_NAMESPACE: &str = "assert";
const TRUTHY_ASSERTIONS: [&str; 2] = ["ok", "isTrue"];
const ASSERT_PARTIAL_OUTPUT: [&str; 3] = ["deepInclude", "deepNestedInclude", "deepOwnInclude"];
const ASSERT_PARTIAL_MATCHERS: [&str; 6] = [
    "partialDeepStrictEqual",
    "containSubset",
    "includeMembers",
    "includeDeepMembers",
    "includeOrderedMembers",
    "includeDeepOrderedMembers",
];
const CHAI_INCLUDES: [&str; 4] = ["include", "includes", "contain", "contains"];
const CHAI_PARTIAL_MATCHERS: [&str; 1] = ["containSubset"];

fn is_assert_namespace(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    (node.is("Identifier") && node.name().as_deref() == Some(ASSERT_NAMESPACE))
        || property_name(Some(node)).as_deref() == Some(ASSERT_NAMESPACE)
}

fn assert_method(callee: Node) -> String {
    if callee.is("Identifier") {
        return if callee.name().as_deref() == Some(ASSERT_NAMESPACE) {
            "ok".into()
        } else {
            String::new()
        };
    }
    if callee.is("MemberExpression") && is_assert_namespace(callee.node("object")) {
        property_name(Some(callee)).unwrap_or_default()
    } else {
        String::new()
    }
}

fn is_includes_call<'s>(node: Option<Node<'s>>, is_array: &IsArray<'_, 's>) -> bool {
    node.is_some_and(|node| {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
        property_name(callee).as_deref() == Some("includes")
            && is_text_argument(node.list("arguments").first().copied().flatten())
            && !is_array(callee.and_then(|callee| callee.node("object")))
    })
}

fn text_verdict(node: Option<Node>) -> Option<Verdict> {
    is_text_argument(node).then_some(Verdict::PartialOutput)
}

/// Whether the value is an array may take reading other files, so it is asked last.
fn included_value_verdict(expected: Option<Node>, is_of_array: impl FnOnce() -> bool) -> Option<Verdict> {
    if expected.is_some_and(|expected| expected.is("ObjectExpression")) {
        return Some(Verdict::PartialMatcher);
    }
    text_verdict(expected).filter(|_| !is_of_array())
}

fn argument(call: Node<'_>, index: usize) -> Option<Node<'_>> {
    call.list("arguments").get(index).copied().flatten()
}

fn assert_verdict<'s>(call: Node<'s>, callee: Node<'s>, is_array: &IsArray<'_, 's>) -> Option<Verdict> {
    let method = assert_method(callee);
    let method = method.as_str();
    if TRUTHY_ASSERTIONS.contains(&method) && is_includes_call(argument(call, 0), is_array) {
        return Some(Verdict::PartialOutput);
    }
    match method {
        "include" => included_value_verdict(argument(call, 1), || is_array(argument(call, 0))),
        "match" => is_fragment_pattern(argument(call, 1)).then_some(Verdict::PartialOutput),
        _ if ASSERT_PARTIAL_OUTPUT.contains(&method) => Some(Verdict::PartialOutput),
        _ => ASSERT_PARTIAL_MATCHERS
            .contains(&method)
            .then_some(Verdict::PartialMatcher),
    }
}

fn chai_method_verdict<'s>(
    call: Node<'s>,
    callee: Node<'s>,
    links: &[Option<String>],
    is_of_array: impl FnOnce() -> bool,
) -> Option<Verdict> {
    let method = property_name(Some(callee)).unwrap_or_default();
    let method = method.as_str();
    let has = |wanted: &str| links.iter().any(|link| link.as_deref() == Some(wanted));
    if CHAI_INCLUDES.contains(&method) {
        return if has("deep") {
            Some(Verdict::PartialOutput)
        } else {
            included_value_verdict(argument(call, 0), is_of_array)
        };
    }
    match method {
        "string" => text_verdict(argument(call, 0)),
        "match" | "matches" => is_fragment_pattern(argument(call, 0)).then_some(Verdict::PartialOutput),
        "members" if CHAI_INCLUDES.iter().any(|include| has(include)) => Some(Verdict::PartialMatcher),
        _ => CHAI_PARTIAL_MATCHERS
            .contains(&method)
            .then_some(Verdict::PartialMatcher),
    }
}

fn chai_verdict<'s>(call: Node<'s>, callee: Node<'s>, is_array: &IsArray<'_, 's>) -> Option<Verdict> {
    let chain = member_links(callee);
    if !is_expect_call(chain.last().copied()) {
        return None;
    }
    let links: Vec<Option<String>> = chain.iter().map(|link| property_name(Some(*link))).collect();
    if links.iter().any(|link| link.as_deref() == Some("not")) {
        return None;
    }
    let is_of_array = || is_array(chain.last().and_then(|root| argument(*root, 0)));
    chai_method_verdict(call, callee, &links, is_of_array)
}

/// `runnerAssertionVerdict`.
pub fn runner_assertion_verdict<'s>(call: Node<'s>, is_array: &IsArray<'_, 's>) -> Option<Verdict> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") && !is_assert_namespace(callee.node("object")) {
        chai_verdict(call, callee, is_array)
    } else {
        assert_verdict(call, callee, is_array)
    }
}
