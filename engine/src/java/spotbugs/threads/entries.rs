//! The entries each method of a class runs under, which `atomicity.rs` reads outside `--spotbugs-exact` (#4057,
//! #4058). A method other code can call is an entry of its own. A private method runs under the entries of the
//! class's methods that call it, on the caller's thread; it is an entry of its own too when nothing in the class's
//! methods calls it, or when any other code of its top-level class names it: a lambda, a method reference, a class
//! declared inside, the enclosing class or a sibling nested class (Java lets each of them call it), since that code
//! may run on another thread. A read and a write count as one thread only when both run under one single entry
//! that is a job's: `run()` of a `Runnable` (a `Thread` is one) or `call()` of a `Callable`, found by type, that no
//! code of the top-level class calls or names directly, since a direct call runs it on the caller's thread too. Any
//! other public method of a shared object may run on several threads at once. What remains: one job instance
//! handed to several threads at once runs its `run()` concurrently, and is no longer reported.
use super::super::Context;
use super::{Method, PrivateCall};
use crate::engine::source::{children, named_children, walk};
use crate::java::helpers::{declarators, has_modifier};
use std::collections::{BTreeSet, HashMap, HashSet};
use tree_sitter::Node;

pub struct Entries {
    /// Each method by its position in the class's methods: the positions of the entries it runs under.
    under: Vec<BTreeSet<usize>>,
    /// The positions of the job entries.
    jobs: HashSet<usize>,
    /// The class's private fields that no code outside its own methods can touch: class and field name.
    confined: HashSet<(String, String)>,
}

impl Entries {
    /// Whether the two methods use a field on one thread: both under the same single job entry, and the field one
    /// only the job class's own code touches.
    pub fn one_thread(&self, first: usize, second: usize, field: &(String, String)) -> bool {
        let [entry] = self.under[first].iter().copied().collect::<Vec<_>>()[..] else { return false };
        self.jobs.contains(&entry) && self.under[first] == self.under[second] && self.confined.contains(field)
    }
}

/// Every method its own entry and none a job: what SpotBugs assumes.
pub fn alone(methods: &[Method]) -> Entries {
    Entries { under: (0..methods.len()).map(|at| BTreeSet::from([at])).collect(), jobs: HashSet::new(), confined: HashSet::new() }
}

const JOBS: [(&str, &str); 2] = [("run", "java.lang.Runnable"), ("call", "java.util.concurrent.Callable")];

/// The positions of the class's `run()` when it is a `Runnable`, and of its `call()` when it is a `Callable`, when
/// the top-level class never calls or names it itself.
fn jobs(context: &Context, own: &str, methods: &[Method], called: &HashSet<&str>) -> HashSet<usize> {
    let index = context.resolver.index;
    let job = |method: &Method| {
        let name = method.declaration.child_by_field_name("name").map(|name| context.text(name)).unwrap_or_default();
        let bare = method.declaration.child_by_field_name("parameters").is_some_and(|list| list.named_child_count() == 0);
        bare && !called.contains(name) && JOBS.iter().any(|(job, kind)| name == *job && index.is_subtype(own, kind))
    };
    methods.iter().enumerate().filter(|(_, method)| job(method)).map(|(at, _)| at).collect()
}

pub fn of<'a>(context: &Context<'a>, own: &str, body: Node<'a>, methods: &[Method<'a>], calls: &[PrivateCall<'a>]) -> Entries {
    let position: HashMap<usize, usize> = methods.iter().enumerate().map(|(at, method)| (method.declaration.id(), at)).collect();
    let counted: HashSet<usize> = calls.iter().map(|(_, _, node)| node.id()).collect();
    let top = top_level(body);
    let escaping = escaping(context, top, &counted);
    let mut under: Vec<BTreeSet<usize>> = methods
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
            let from = under[*caller].clone();
            let before = under[to].len();
            under[to].extend(from);
            changed |= under[to].len() != before;
        }
    }
    // Code that may run on another thread inside the class: no job at all, whatever it touches.
    let jobs = if spawns(body) { HashSet::new() } else { jobs(context, own, methods, &called(context, top, own)) };
    Entries { under, jobs, confined: confined(context, own, body, top) }
}

/// Whether the class body holds a lambda, a method reference, an anonymous class or a local class.
fn spawns(body: Node) -> bool {
    let mut found = false;
    walk(body, |node| {
        found |= match node.kind() {
            "lambda_expression" | "method_reference" => true,
            "object_creation_expression" => node.child_by_field_name("body").is_some() || children(node).iter().any(|part| part.kind() == "class_body"),
            kind if kind.ends_with("_declaration") && node.id() != body.id() => {
                matches!(kind, "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration") && node.parent().is_some_and(|parent| parent.kind() == "block")
            }
            _ => false,
        };
    });
    found
}

/// The class body nearest around a node.
fn body_of(node: Node) -> Option<Node> {
    let mut at = node.parent();
    while let Some(node) = at {
        if matches!(node.kind(), "class_body" | "enum_body" | "interface_body") {
            return Some(node);
        }
        at = node.parent();
    }
    None
}

/// The class's private fields whose name the top-level class uses only bare or on `this` inside the class body
/// itself: no other object's field and no code of another class can reach them.
fn confined(context: &Context, own: &str, body: Node, top: Node) -> HashSet<(String, String)> {
    let declared: Vec<String> = named_children(body)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration" && has_modifier(*member, "private"))
        .flat_map(declarators)
        .filter_map(|declarator| declarator.child_by_field_name("name").map(|name| context.text(name).to_string()))
        .collect();
    let mut reached: HashSet<&str> = HashSet::new();
    walk(top, |node| {
        let inside = body_of(node).is_some_and(|nearest| nearest.id() == body.id());
        match node.kind() {
            "field_access" => {
                let on_this = node.child_by_field_name("object").is_some_and(|object| object.kind() == "this");
                if !(on_this && inside) {
                    reached.extend(node.child_by_field_name("field").map(|field| context.text(field)));
                }
            }
            "identifier" if !inside => {
                let parent = node.parent();
                let named = parent.is_some_and(|parent| {
                    let field = |name: &str| parent.child_by_field_name(name).is_some_and(|child| child.id() == node.id());
                    (parent.kind() == "field_access" && field("field")) || (parent.kind() == "method_invocation" && field("name"))
                });
                if !named {
                    reached.insert(context.text(node));
                }
            }
            _ => {}
        }
    });
    declared.into_iter().filter(|field| !reached.contains(field.as_str())).map(|field| (own.to_string(), field)).collect()
}

/// The outermost class around `node`: every class nested in it may call a nested class's private methods.
fn top_level(node: Node) -> Node {
    let mut at = node;
    while let Some(parent) = at.parent().filter(|parent| parent.kind() != "program") {
        at = parent;
    }
    at
}

/// The names of the class's methods the top-level class calls or names directly: calls not on `super` that resolve
/// to the class or one of its supertypes, or do not resolve, and method references.
fn called<'a>(context: &Context<'a>, top: Node<'a>, own: &str) -> HashSet<&'a str> {
    let index = context.resolver.index;
    let mut names = HashSet::new();
    walk(top, |node| {
        let reaches = || {
            let on_super = node.child_by_field_name("object").is_some_and(|object| object.kind() == "super");
            !on_super && context.resolver.resolve_call(node).is_none_or(|call| call.declaring == own || index.is_subtype(own, &call.declaring))
        };
        let name = match node.kind() {
            "method_invocation" if reaches() => node.child_by_field_name("name"),
            "method_reference" => named_children(node).into_iter().filter(|part| part.kind() == "identifier").last(),
            _ => None,
        };
        names.extend(name.map(|name| context.file.text_of(name)));
    });
    names
}

/// The names of the methods the top-level class's code calls or names where `private_calls` does not follow it:
/// outside the class's own methods, inside lambdas and classes declared inside, through method references, or
/// through calls it could not resolve.
fn escaping<'a>(context: &Context<'a>, top: Node<'a>, counted: &HashSet<usize>) -> HashSet<&'a str> {
    let mut names = HashSet::new();
    walk(top, |node| {
        let name = match node.kind() {
            "method_invocation" if !counted.contains(&node.id()) => node.child_by_field_name("name"),
            "method_reference" => named_children(node).into_iter().filter(|part| part.kind() == "identifier").last(),
            _ => None,
        };
        names.extend(name.map(|name| context.file.text_of(name)));
    });
    names
}
