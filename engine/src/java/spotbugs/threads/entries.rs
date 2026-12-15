//! The entries each method of a class runs under, which `atomicity.rs` reads outside `--spotbugs-exact` (#4057,
//! #4058): a read and a write made under the same single entry happen on one thread, so neither a stale value nor
//! a lost update can come from them. A method other code can call is an entry of its own. A private method runs
//! under the entries of the class's methods that call it, on the caller's thread. It is an entry of its own too
//! when nothing in the class's methods calls it, or when a lambda, a method reference or a class declared inside
//! names it: that code may run on another thread.
use super::super::Context;
use super::{Method, PrivateCall};
use crate::engine::source::{named_children, walk};
use crate::java::helpers::has_modifier;
use std::collections::{BTreeSet, HashMap, HashSet};
use tree_sitter::Node;

/// Each method by its position in the class's methods: the positions of the entries it runs under.
pub type Entries = Vec<BTreeSet<usize>>;

/// Every method its own entry: what SpotBugs assumes.
pub fn alone(methods: &[Method]) -> Entries {
    (0..methods.len()).map(|at| BTreeSet::from([at])).collect()
}

pub fn of<'a>(context: &Context<'a>, body: Node<'a>, methods: &[Method<'a>], calls: &[PrivateCall<'a>]) -> Entries {
    let position: HashMap<usize, usize> = methods.iter().enumerate().map(|(at, method)| (method.declaration.id(), at)).collect();
    let counted: HashSet<usize> = calls.iter().map(|(_, _, node)| node.id()).collect();
    let escaping = escaping(context, body, &counted);
    let mut entries: Entries = methods
        .iter()
        .enumerate()
        .map(|(at, method)| {
            let name = method.declaration.child_by_field_name("name").map(|name| context.text(name)).unwrap_or_default();
            let called = calls.iter().any(|(_, callee, _)| *callee == method.declaration.id());
            let inner = has_modifier(method.declaration, "private") && called && !escaping.contains(name);
            if inner { BTreeSet::new() } else { BTreeSet::from([at]) }
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for (caller, callee, _) in calls {
            let Some(&to) = position.get(callee) else { continue };
            let from = entries[*caller].clone();
            let before = entries[to].len();
            entries[to].extend(from);
            changed |= entries[to].len() != before;
        }
    }
    entries
}

/// The names of the methods the class's code calls or names where `private_calls` does not follow it: inside
/// lambdas and classes declared inside, through method references, or through calls it could not resolve.
fn escaping<'a>(context: &Context<'a>, body: Node<'a>, counted: &HashSet<usize>) -> HashSet<&'a str> {
    let mut names = HashSet::new();
    walk(body, |node| {
        let name = match node.kind() {
            "method_invocation" if !counted.contains(&node.id()) => node.child_by_field_name("name"),
            "method_reference" => named_children(node).into_iter().filter(|part| part.kind() == "identifier").last(),
            _ => None,
        };
        names.extend(name.map(|name| context.file.text_of(name)));
    });
    names
}
