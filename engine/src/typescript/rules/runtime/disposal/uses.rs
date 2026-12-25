//! The uses after an `await` that nothing guards. Ported from `after-await-uses.mts`.
use super::flags::{is_guard_name, nodes_of};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const EVENT_METHODS: &[&str] = &["fire", "emit"];
const RESOURCE_CALLS: &[&str] = &[
    "setTimeout",
    "setInterval",
    "spawn",
    "fork",
    "createModel",
    "createTerminal",
];
const ANY_RECEIVER: &[&str] = &["createModel", "createTerminal"];
const PROCESS_RECEIVERS: &[&str] = &["cp", "child_process", "childProcess"];
const GLOBAL_RECEIVERS: &[&str] = &["window", "globalThis", "self", "global"];
const TIMERS: &[&str] = &["setTimeout", "setInterval"];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Event,
    Resource,
}

pub struct Use<'v> {
    pub node: Node<'v>,
    pub kind: Kind,
}

fn roots_at_this(node: Node) -> bool {
    let mut current = node;
    while current.is("MemberExpression") {
        match current.node("object") {
            Some(object) => current = object,
            None => break,
        }
    }
    current.is("ThisExpression")
}

fn member_resource(name: &str, receiver: Option<Node>) -> bool {
    let owner = name_of(receiver).unwrap_or_default();
    ANY_RECEIVER.contains(&name)
        || (TIMERS.contains(&name) && GLOBAL_RECEIVERS.contains(&owner.as_str()))
        || (PROCESS_RECEIVERS.contains(&owner.as_str()) && RESOURCE_CALLS.contains(&name))
}

/// `calleeName` of `call-text.mts`.
fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    name_of(Some(property))
}

fn use_of(node: Node) -> Option<Use> {
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee")?;
    let name = callee_name(callee)?;
    let member = Some(callee).filter(|callee| callee.is("MemberExpression"));
    if let Some(member) = member
        && EVENT_METHODS.contains(&name.as_str())
        && member.node("object").is_some_and(roots_at_this)
    {
        return Some(Use {
            node,
            kind: Kind::Event,
        });
    }
    let started = match member {
        None => RESOURCE_CALLS.contains(&name.as_str()),
        Some(member) => member_resource(&name, member.node("object")),
    };
    let awaited = TIMERS.contains(&name.as_str()) && node.parent().is_some_and(|parent| parent.is("AwaitExpression"));
    (started && !awaited).then_some(Use {
        node,
        kind: Kind::Resource,
    })
}

fn is_guard(node: Node, flags: &[String]) -> bool {
    if node.is("MemberExpression") && !node.flag("computed") {
        return node
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| name_of(Some(property)))
            .is_some_and(|name| flags.contains(&name) || is_guard_name(&name));
    }
    node.is("Identifier") && name_of(Some(node)).is_some_and(|name| is_guard_name(&name))
}

fn block_of(node: Node) -> Option<Node> {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let block = pending[index]
            .ancestors()
            .find(|ancestor| ancestor.is("BlockStatement"))?;
        let owner = block.parent()?;
        if !matches!(owner.kind(), "TryStatement" | "CatchClause") {
            return Some(block);
        }
        pending.push(owner);
        index += 1;
    }
    None
}

/// `unguardedUses`: the events and resources a method starts after an `await` with no guard between them.
pub fn unguarded_uses<'v>(method: Node<'v>, flags: &[String]) -> Vec<Use<'v>> {
    let nodes = nodes_of(method);
    let awaits: Vec<Node> = nodes
        .iter()
        .copied()
        .filter(|node| node.is("AwaitExpression"))
        .collect();
    nodes
        .iter()
        .copied()
        .filter_map(use_of)
        .filter(|used| {
            let last = awaits
                .iter()
                .filter(|awaited| awaited.end() <= used.node.start())
                .filter(|awaited| block_of(**awaited).is_some_and(|block| block.contains(used.node)))
                .next_back();
            let Some(last) = last else { return false };
            !nodes
                .iter()
                .filter(|node| node.start() >= last.end() && node.end() <= used.node.end())
                .any(|node| is_guard(*node, flags))
        })
        .collect()
}
