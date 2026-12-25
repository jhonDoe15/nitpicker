//! `parseExpectCallExpression` and `parseExpectTypeOfCallExpression` of the vitest plugin, and `parseJestExpectCall` of
//! the jest plugin: the members of an `expect` chain sorted into modifiers, the matcher and what follows it.
use super::super::super::support::view::Node;
use super::{FnCall, Parsed, value};

const LANGUAGE_CHAINS: [&str; 18] = [
    "also", "and", "at", "be", "been", "but", "does", "has", "have", "is", "itself", "of", "same", "still", "that",
    "to", "which", "with",
];
const FLAG_CHAINS: [&str; 6] = ["all", "any", "deep", "nested", "ordered", "own"];
const DUAL_ROLE_CHAINS: [&str; 9] = [
    "a",
    "an",
    "contain",
    "contains",
    "include",
    "includes",
    "length",
    "lengthOf",
    "respondTo",
];
const EXPECT_MODIFIERS: [&str; 3] = ["not", "rejects", "resolves"];
const EXPECT_API_METHODS: [&str; 3] = ["element", "poll", "soft"];
const PROMISE_MODIFIERS: [&str; 2] = ["rejects", "resolves"];
const EXPECT_TYPE_OF_MODIFIERS: [&str; 11] = [
    "not",
    "resolves",
    "returns",
    "branded",
    "asserts",
    "constructorParameters",
    "parameters",
    "thisParameter",
    "guards",
    "instance",
    "items",
];

#[derive(Clone, Copy, PartialEq)]
enum Link {
    ExpectApi,
    Matcher,
    LanguageChain,
    Modifier,
    Unknown,
}

struct Chained<'v> {
    link: Link,
    member: Node<'v>,
    call: Option<Node<'v>>,
}

fn chainable(name: &str) -> bool {
    LANGUAGE_CHAINS.contains(&name) || FLAG_CHAINS.contains(&name) || DUAL_ROLE_CHAINS.contains(&name)
}

/// `getCallExpression`: the call a member is the property of the callee of.
fn call_of(member: Node) -> Option<Node> {
    let parent = member.parent().filter(|parent| parent.is("MemberExpression"))?;
    parent
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(parent))
}

fn classify<'v>(member: Node<'v>, first_of_static: bool) -> Chained<'v> {
    let name = value(member);
    let call = call_of(member);
    let link = if call.is_some() {
        if first_of_static && EXPECT_API_METHODS.contains(&name.as_str()) {
            Link::ExpectApi
        } else if first_of_static && name == "any" {
            Link::Matcher
        } else if EXPECT_MODIFIERS.contains(&name.as_str())
            || chainable(&name) && !DUAL_ROLE_CHAINS.contains(&name.as_str())
        {
            Link::LanguageChain
        } else {
            Link::Matcher
        }
    } else if first_of_static && name == "assert" {
        Link::ExpectApi
    } else if chainable(&name) {
        Link::LanguageChain
    } else if !EXPECT_MODIFIERS.contains(&name.as_str()) {
        Link::Unknown
    } else {
        Link::Modifier
    };
    Chained { link, member, call }
}

fn invalid_chain(chains: &[Chained], matcher: Option<usize>) -> bool {
    let modifiers = &chains[..matcher.unwrap_or(chains.len())];
    if modifiers.iter().any(|chain| {
        chain.link == Link::Unknown || !matches!(chain.link, Link::ExpectApi | Link::Matcher) && chain.call.is_some()
    }) {
        return true;
    }
    let names: Vec<String> = modifiers
        .iter()
        .filter(|chain| chain.link == Link::Modifier)
        .map(|chain| value(chain.member))
        .collect();
    if names.iter().filter(|name| *name == "not").count() > 1
        || names
            .iter()
            .filter(|name| PROMISE_MODIFIERS.contains(&name.as_str()))
            .count()
            > 1
    {
        return true;
    }
    let after = &chains[matcher.map_or(0, |at| at + 1)..];
    !after.iter().all(|chain| {
        chain.link != Link::Unknown && (matches!(chain.link, Link::ExpectApi | Link::Matcher) || chain.call.is_none())
    })
}

/// `findTopMostCallExpression`.
pub fn top_most_call(node: Node) -> Node {
    let mut top = node;
    let mut parent = node.parent();
    while let Some(at) = parent {
        if at.is("CallExpression") {
            top = at;
        } else if !at.is("MemberExpression") {
            break;
        }
        parent = at.parent();
    }
    top
}

fn head_in_member(call: &FnCall) -> bool {
    call.head.parent().is_some_and(|parent| parent.is("MemberExpression"))
}

fn head_call<'v>(call: &FnCall<'v>) -> Option<Node<'v>> {
    call.head.parent().filter(|parent| parent.is("CallExpression"))
}

fn not_found(node: Node<'_>) -> Parsed<'_> {
    if node.parent().is_some_and(|parent| parent.is("MemberExpression")) {
        Parsed::Reason("matcher-not-called")
    } else {
        Parsed::Reason("matcher-not-found")
    }
}

pub fn parse_expect<'v>(node: Node<'v>, top: Node<'v>, mut call: FnCall<'v>) -> Option<Parsed<'v>> {
    let in_member = head_in_member(&call);
    let chains: Vec<Chained> = call
        .members
        .iter()
        .enumerate()
        .map(|(index, member)| classify(*member, index == 0 && in_member))
        .collect();
    let matcher = chains.iter().position(|chain| chain.link == Link::Matcher);
    if node.parent().is_some_and(|parent| parent.is("MemberExpression")) && top != node {
        return None;
    }
    if invalid_chain(&chains, matcher) {
        return Some(Parsed::Reason("modifier-unknown"));
    }
    let Some(at) = matcher else {
        return Some(not_found(node));
    };
    let api = chains.iter().find(|chain| chain.link == Link::ExpectApi);
    call.expect_api = api.map(|api| value(api.member));
    call.expect_call = api.and_then(|api| api.call).or_else(|| head_call(&call));
    call.matcher = Some(chains[at].member);
    call.modifiers = chains[..at]
        .iter()
        .filter(|chain| chain.link == Link::Modifier)
        .map(|chain| chain.member)
        .collect();
    call.members.truncate(at + 1);
    Some(Parsed::Call(call))
}

pub fn parse_expect_type_of<'v>(node: Node<'v>, top: Node<'v>, mut call: FnCall<'v>) -> Option<Parsed<'v>> {
    let matcher = call.members.iter().position(|member| call_of(*member).is_some());
    let modifiers: Vec<Node> = call.members[..matcher.unwrap_or(call.members.len())].to_vec();
    if node.parent().is_some_and(|parent| parent.is("MemberExpression")) && top != node {
        return None;
    }
    let unknown = modifiers
        .iter()
        .any(|member| !EXPECT_TYPE_OF_MODIFIERS.contains(&value(*member).as_str()));
    let nots = modifiers.iter().filter(|member| value(**member) == "not").count();
    let modifier_called =
        matcher.is_some_and(|at| EXPECT_TYPE_OF_MODIFIERS.contains(&value(call.members[at]).as_str()));
    if unknown || nots > 1 || modifier_called {
        return Some(Parsed::Reason("modifier-unknown"));
    }
    let Some(at) = matcher else {
        return Some(not_found(node));
    };
    call_of(call.members[at])?;
    call.matcher = Some(call.members[at]);
    call.expect_call = head_call(&call);
    call.modifiers = modifiers;
    Some(Parsed::Call(call))
}

/// `parseJestExpectCall` with `parseJestFnCallWithReasonInner`'s handling of its reasons: the first member that is
/// called is the matcher, and the members before it are at most one of `not`, `resolves` and `rejects`, or
/// `resolves`/`rejects` and then `not`.
pub fn parse_jest_expect<'v>(node: Node<'v>, top: Node<'v>, mut call: FnCall<'v>) -> Option<Parsed<'v>> {
    let mut modifiers: Vec<Node<'v>> = Vec::new();
    let mut matcher = None;
    let mut reason = "matcher-not-found";
    for (index, member) in call.members.iter().enumerate() {
        if member
            .parent()
            .and_then(|parent| parent.parent())
            .is_some_and(|grand| grand.is("CallExpression"))
        {
            matcher = Some(index);
            break;
        }
        let name = value(*member);
        let allowed = match modifiers.as_slice() {
            [] => EXPECT_MODIFIERS.contains(&name.as_str()),
            [first] => name == "not" && PROMISE_MODIFIERS.contains(&value(*first).as_str()),
            _ => false,
        };
        if !allowed {
            reason = "modifier-unknown";
            break;
        }
        modifiers.push(*member);
    }
    let Some(at) = matcher else {
        if top != node {
            return None;
        }
        let called_on = node.parent().is_some_and(|parent| parent.is("MemberExpression"));
        return Some(Parsed::Reason(if reason == "matcher-not-found" && called_on {
            "matcher-not-called"
        } else {
            reason
        }));
    };
    call.matcher = Some(call.members[at]);
    call.expect_call = head_call(&call);
    call.modifiers = modifiers;
    call.members.truncate(at + 1);
    Some(Parsed::Call(call))
}
