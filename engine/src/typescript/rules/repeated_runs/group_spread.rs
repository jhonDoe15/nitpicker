//! `no-accumulating-group-spread`: a group of a Map or object copied into a new array on every pass that adds to
//! it. Ported from `no-accumulating-group-spread.mts`.
use super::invariance::open_repeat;
use super::keyed_loop::is_once_per_map_key;
use super::{called_member, member_name, unwrapped};
use crate::engine::nodes::highest;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-accumulating-group-spread";

struct Group<'v> {
    target: Node<'v>,
    key: Node<'v>,
}

fn message(target: &str, key: &str) -> String {
    format!(
        "`{target}` gets a new copy of the whole group of `{key}` on every pass of this loop or callback, so a group \
         of n items costs \
         n²/2 element copies. Get the group once and push onto it, and create it with `[value]` when it is missing \
         (`const group = \
         groups.get(key); if (group) group.push(value); else groups.set(key, [value]);`). An exception fits only when \
         every group stays a handful of items."
    )
}

fn stored_group(node: Node) -> Option<Group> {
    let read = unwrapped(node);
    if read.is("MemberExpression") && read.flag("computed") {
        return Some(Group {
            target: read.node("object")?,
            key: read.node("property")?,
        });
    }
    let arguments = read.nodes("arguments");
    if !read.is("CallExpression") || arguments.len() != 1 {
        return None;
    }
    let member = called_member(read).filter(|member| member_name(*member).as_deref() == Some("get"))?;
    Some(Group {
        target: member.node("object")?,
        key: arguments[0],
    })
}

fn read_group(spread: Node) -> Option<Group> {
    let fallback = unwrapped(spread.node("argument")?);
    let right = fallback
        .node("right")
        .filter(|right| right.is("ArrayExpression") && right.list("elements").is_empty());
    let falls_back =
        fallback.is("LogicalExpression") && matches!(fallback.text("operator").as_deref(), Some("??" | "||"));
    if !falls_back || right.is_none() {
        return None;
    }
    stored_group(fallback.node("left")?)
}

fn outermost(node: Node) -> Node {
    highest(node, Node::parent, |parent, current| {
        unwrapped_once(*parent) == Some(*current)
    })
}
fn unwrapped_once(node: Node) -> Option<Node> {
    let wraps = matches!(
        node.kind(),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSTypeAssertion" | "TSNonNullExpression" | "ChainExpression"
    );
    if wraps { node.node("expression") } else { None }
}

fn written_group(written: Node) -> Option<Group> {
    let array = outermost(written);
    let parent = array.parent()?;
    if parent.is("AssignmentExpression") {
        let assigns = parent.text("operator").as_deref() == Some("=") && parent.node("right") == Some(array);
        return if assigns {
            stored_group(parent.node("left")?)
        } else {
            None
        };
    }
    let arguments = parent.nodes("arguments");
    if !parent.is("CallExpression") || arguments.get(1) != Some(&array) {
        return None;
    }
    let member = called_member(parent).filter(|member| member_name(*member).as_deref() == Some("set"))?;
    (arguments.len() == 2).then(|| Group {
        target: member.node("object").expect("object"),
        key: arguments[0],
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let of = |node: Node| &text[node.start() as usize..node.end() as usize];
    let mut found = Vec::new();
    for spread in view.nodes().filter(|node| node.is("SpreadElement")) {
        let Some(array) = spread
            .parent()
            .filter(|array| array.is("ArrayExpression") && array.list("elements").first() == Some(&Some(spread)))
        else {
            continue;
        };
        let (Some(read), Some(written)) = (read_group(spread), written_group(array)) else {
            continue;
        };
        let same = of(unwrapped(read.target)) == of(unwrapped(written.target))
            && of(unwrapped(read.key)) == of(unwrapped(written.key));
        if same
            && open_repeat(array)
                .is_some_and(|repeat| !is_once_per_map_key(scopes, repeat, written.target, written.key))
        {
            found.push((
                spread,
                message(of(unwrapped(written.target)), of(unwrapped(written.key))),
            ));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
