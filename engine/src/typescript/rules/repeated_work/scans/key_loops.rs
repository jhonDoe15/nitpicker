//! `key-loops.mts`: loops that run once per key, and collections changed inside a part of the code.
use crate::typescript::rules::repeated_runs::invariance::{Repeat, RepeatKind};
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node};
use crate::typescript::rules::repeated_work::{plain, text_of};
use crate::typescript::rules::support::view::Node;

const MUTATORS: &[&str] = &["add", "delete", "push", "set", "splice", "unshift"];

fn iterated(repeat: Repeat) -> Option<Node> {
    if repeat.node.is("ForOfStatement") {
        return repeat.node.node("right");
    }
    let call = repeat
        .node
        .parent()
        .filter(|call| repeat.kind == RepeatKind::Callback && call.is("CallExpression"))?;
    called_member(call)?.node("object")
}

fn is_key_list(text: &str, node: Node, map: &str) -> bool {
    let value = plain(node);
    if value.is("NewExpression") {
        return value
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Set"));
    }
    let member = if value.is("CallExpression") {
        called_member(value)
    } else {
        None
    };
    member_name(member.unwrap_or(value)).as_deref() == Some("keys")
        || text_of(text, value) == map
        || member
            .and_then(|member| member.node("object"))
            .is_some_and(|object| text_of(text, plain(object)) == map)
}

/// `runsOncePerKey`: the loop walks the keys of the collection, or a set.
pub fn runs_once_per_key(text: &str, repeat: Repeat, map: Node) -> bool {
    iterated(repeat).is_some_and(|list| is_key_list(text, list, text_of(text, plain(map))))
}

/// `changedInside`: a mutating call on one of the receivers within the area.
pub fn changed_inside(text: &str, area: Node, receivers: &[Node]) -> bool {
    let texts: Vec<&str> = receivers.iter().map(|node| text_of(text, plain(*node))).collect();
    some_node(area, &mut |node| {
        let member = if node.is("CallExpression") {
            called_member(node)
        } else {
            None
        };
        member.is_some_and(|member| {
            MUTATORS.contains(&member_name(member).unwrap_or_default().as_str())
                && member
                    .node("object")
                    .is_some_and(|object| texts.contains(&text_of(text, plain(object))))
        })
    })
}
