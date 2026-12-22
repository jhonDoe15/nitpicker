//! Which body runs a node, async or sync, its `.await` points, and the loop around a node with
//! whether the branch holding the node leaves it.
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{LOOPS, View, callee, receiver};
use crate::rust::tree::ROOT;
use std::collections::{HashMap, HashSet};

/// The kinds that open a body of code: functions, closures and async blocks.
pub(super) const BODIES: &[&str] = &["function_item", "closure_expression", "async_block"];

/// Calls that run the closure they are given where blocking is allowed, by the name they call.
const BLOCKING_CALLS: &[&str] = &["spawn_blocking", "block_in_place"];

/// Calls that run the closure they are given on a thread of their own, by how their path ends.
const THREAD_CALLS: &[&str] = &["thread::spawn", "thread::scope"];

/// What a receiver's text holds when the closures of its methods run on other threads: a rayon
/// parallel iterator or a `thread::Builder`.
const THREAD_RECEIVERS: &[&str] = &[".par_", ".into_par_", "thread::Builder"];

const RAYON: &str = "rayon::";

/// The kind of body that runs a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    AsyncFn,
    AsyncBlock,
    AsyncClosure,
    /// A function that is not `async`.
    Fn,
    /// A closure that is not `async`: it runs where it is called, mostly in the body around it.
    Closure,
    /// A sync closure handed to `spawn_blocking`, `block_in_place`, `std::thread::spawn` or
    /// rayon: sync even inside an async body.
    Blocking,
}

impl BodyKind {
    /// Whether the body is async, so `.await` may suspend it.
    pub fn is_async(self) -> bool {
        matches!(self, BodyKind::AsyncFn | BodyKind::AsyncBlock | BodyKind::AsyncClosure)
    }
}

/// A function, closure or async block, with its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub node: u32,
    pub kind: BodyKind,
}

/// The innermost loop around a node, and whether the branch holding the node, or a branch around
/// that one inside the loop, leaves the loop by `break`, `return` or `?`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopContext {
    pub node: u32,
    pub leaves: bool,
}

/// Per node, its innermost body, loop and branch; per body, its kind and `.await` points. A branch
/// is an `if` or `else` block, a `match` arm or a loop body.
pub struct Context {
    owner: Vec<u32>,
    loops: Vec<u32>,
    branch: Vec<u32>,
    kinds: HashMap<u32, BodyKind>,
    awaits: HashMap<u32, Vec<u32>>,
    leaving: HashSet<u32>,
}

impl Context {
    /// The context of every node of a file.
    pub fn of(view: &View) -> Context {
        let count = view.nodes.len();
        let mut context = Context {
            owner: vec![ROOT; count],
            loops: vec![ROOT; count],
            branch: vec![ROOT; count],
            kinds: HashMap::new(),
            awaits: HashMap::new(),
            leaving: HashSet::new(),
        };
        for node in view.all() {
            if let Some(parent) = view.parent(node) {
                context.inherit(view, node, parent);
            }
            match view.kind(node) {
                kind if BODIES.contains(&kind) => {
                    context.kinds.insert(node, kind_of(view, node));
                }
                "await_expression" => {
                    let owner = context.owner[node as usize];
                    context.awaits.entry(owner).or_default().push(node);
                }
                "return_expression" | "try_expression" | "break_expression" => {
                    context.exit(view, node);
                }
                _ => {}
            }
        }
        context.chain(view);
        context
    }

    fn inherit(&mut self, view: &View, node: u32, parent: u32) {
        let (at, up) = (node as usize, parent as usize);
        if BODIES.contains(&view.kind(parent)) {
            self.owner[at] = parent;
            return;
        }
        self.owner[at] = self.owner[up];
        let field = view.nodes[at].field;
        let repeated = matches!(field, Some("body" | "condition" | "pattern"));
        let looped = repeated && LOOPS.contains(&view.kind(parent));
        self.loops[at] = if looped { parent } else { self.loops[up] };
        self.branch[at] = if is_branch(view, node, parent) {
            node
        } else if looped {
            ROOT
        } else {
            self.branch[up]
        };
    }

    /// Records the branch an exit sits in when the exit leaves the loop around it: a `return` or
    /// `?` always does, a `break` unless it ends a labeled block inside the loop.
    fn exit(&mut self, view: &View, node: u32) {
        let at = node as usize;
        if self.branch[at] == ROOT {
            return;
        }
        if view.kind(node) == "break_expression" {
            let Some(target) = target(view, node) else { return };
            let around = self.loops[at];
            if view.kind(target) == "block" && around != ROOT && target > around {
                return;
            }
        }
        self.leaving.insert(self.branch[at]);
    }

    /// Spreads leaving down: a branch leaves its loop when it holds an exit or sits in a branch of
    /// the same loop that leaves.
    fn chain(&mut self, view: &View) {
        let mut chained = HashSet::new();
        for node in view.all() {
            let branch = self.branch[node as usize] == node;
            let Some(parent) = view.parent(node).filter(|_| branch) else { continue };
            let outer = self.branch[parent as usize];
            let body = LOOPS.contains(&view.kind(parent));
            if self.leaving.contains(&node) || (!body && chained.contains(&outer)) {
                chained.insert(node);
            }
        }
        self.leaving = chained;
    }

    /// The innermost body around a node.
    pub fn body(&self, node: u32) -> Option<Body> {
        let owner = self.owner[node as usize];
        self.kinds.get(&owner).map(|kind| Body { node: owner, kind: *kind })
    }

    /// The body whose thread runs a node: plain closures are passed over.
    pub fn runs_in(&self, node: u32) -> Option<Body> {
        let mut body = self.body(node)?;
        while body.kind == BodyKind::Closure {
            body = self.body(body.node)?;
        }
        Some(body)
    }

    /// The `.await` points of a body, not those of the bodies nested in it.
    pub fn awaits(&self, body: u32) -> &[u32] {
        self.awaits.get(&body).map(Vec::as_slice).unwrap_or_default()
    }

    /// The innermost loop around a node in its body, and whether the node's branch leaves it.
    pub fn in_loop(&self, node: u32) -> Option<LoopContext> {
        let at = self.loops[node as usize];
        let leaves = self.leaving.contains(&self.branch[node as usize]);
        (at != ROOT).then_some(LoopContext { node: at, leaves })
    }
}

/// Whether a node is a branch of its parent: an `if` or `else` block, a `match` arm or a loop body.
fn is_branch(view: &View, node: u32, parent: u32) -> bool {
    let field = view.nodes[node as usize].field;
    match view.kind(parent) {
        "if_expression" => field == Some("consequence"),
        "else_clause" => view.kind(node) == "block",
        "match_block" => view.kind(node) == "match_arm",
        kind => LOOPS.contains(&kind) && field == Some("body"),
    }
}

/// The loop or labeled block a `break` ends, inside its body.
fn target(view: &View, node: u32) -> Option<u32> {
    let label = label_of(view, node);
    let mut at = view.parent(node);
    while let Some(outer) = at {
        let kind = view.kind(outer);
        if BODIES.contains(&kind) {
            return None;
        }
        let looping = LOOPS.contains(&kind);
        let hit = match label {
            None => looping,
            Some(label) => (looping || kind == "block") && label_of(view, outer) == Some(label),
        };
        if hit {
            return Some(outer);
        }
        at = view.parent(outer);
    }
    None
}

fn label_of<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    let label = view.children(node).iter().find(|child| view.kind(**child) == "label");
    label.map(|label| view.text(*label))
}

fn kind_of(view: &View, node: u32) -> BodyKind {
    let asynchronous = is_async(view, node);
    match view.kind(node) {
        "function_item" if asynchronous => BodyKind::AsyncFn,
        "function_item" => BodyKind::Fn,
        "async_block" => BodyKind::AsyncBlock,
        _ if asynchronous => BodyKind::AsyncClosure,
        _ if handed_off(view, node) => BodyKind::Blocking,
        _ => BodyKind::Closure,
    }
}

/// Whether a function, closure or block is `async`: its own `async` keyword or its `fn` modifiers'.
pub fn is_async(view: &View, node: u32) -> bool {
    let marked = |id: u32| view.marks(id).split(' ').any(|mark| mark == "async");
    let modifiers = |id: &u32| view.kind(*id) == "function_modifiers" && marked(*id);
    marked(node) || view.children(node).iter().any(modifiers)
}

/// Whether a closure is an argument of a call that runs it on another thread or where blocking is
/// allowed.
fn handed_off(view: &View, closure: u32) -> bool {
    let list = view.parent(closure).filter(|list| view.kind(*list) == "arguments");
    let Some(call) = list.and_then(|list| view.parent(list)) else { return false };
    let Some(function) = view.field(call, "function") else { return false };
    let function = view.field(function, "function").unwrap_or(function);
    let path = resolved(view, function).unwrap_or_else(|| view.text(function).to_string());
    let named = path.rsplit("::").next().unwrap_or_default();
    let threaded = |on: u32| THREAD_RECEIVERS.iter().any(|held| view.text(on).contains(held));
    callee(view, call).is_some_and(|name| BLOCKING_CALLS.contains(&name))
        || BLOCKING_CALLS.contains(&named)
        || THREAD_CALLS.iter().any(|ending| path.ends_with(ending))
        || path.starts_with(RAYON)
        || receiver(view, call).is_some_and(threaded)
}
