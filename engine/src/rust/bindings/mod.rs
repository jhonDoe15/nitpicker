//! Binding facts a Rust rule asks about, built once per file next to its `RustTree` and reached
//! through `View::bindings`: the type the source gives each binding, where the value of a `let`
//! binding is surely alive, the guards no binding holds, which body runs a node (async or sync),
//! and the loop around it. They answer from the source and the crate model; where neither says, a
//! hint is `Unknown` or a fact is absent, and a rule does not report.
mod context;
mod hints;
mod paths;
mod scopes;
mod temporaries;
#[cfg(test)]
mod tests;

pub use context::{Body, BodyKind, LoopContext};
pub use hints::{Guard, Hint};
pub use temporaries::Temporary;

use crate::rust::rules::crates::model_of;
use crate::rust::rules::support::View;
use crate::rust::tree::RustTree;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// A name a pattern binds: a `let`, a parameter of a function or closure, or the pattern of an
/// `if let`, `while let`, `for` or `match` arm.
pub struct Binding {
    pub name: String,
    /// The identifier that binds the name.
    pub node: u32,
    /// The node holding the pattern: a `let_declaration`, `parameter`, `closure_parameters`,
    /// `let_condition`, `for_expression` or `match_arm`.
    pub holder: u32,
    pub hint: Hint,
    /// The bytes where the name reads this binding, unless a later binding shadows it there.
    pub scope: Range<usize>,
    /// Where the value of a `let` binding is surely alive; `None` for the other bindings.
    pub live: Option<Live>,
}

/// Where a value is surely alive: from where it is bound to the first point that may end it, so a
/// `drop(x)` in one branch ends it too.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub start: usize,
    pub end: usize,
    pub by: End,
}

impl Live {
    /// Whether the value is alive at a byte of the file.
    pub fn covers(&self, byte: usize) -> bool {
        self.start <= byte && byte < self.end
    }
}

/// What ends a value's life. Shadowing is not here: the shadowed value stays alive to the end of
/// its block unless the shadowing `let` moves it (`let g = take(g);`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The end of the block that holds the `let`.
    Block,
    /// `drop(x)` or `mem::drop(x)`: the call.
    Dropped(u32),
    /// A move: the call taking the value as an argument, a `let` taking it whole, or `return x`.
    /// A value of a `Copy` type reads as moved too; for guards and other owned values it is exact.
    Moved(u32),
    /// `x = ..`: the assignment, which drops the old value.
    Reassigned(u32),
    /// The end of a temporary's statement, `if` condition, `match` or `if let`.
    Statement,
}

/// The edition of the crate: it decides how long the temporaries of an `if let` scrutinee live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// To the end of the whole `if let`, `else` included.
    E2021,
    /// To the end of the `if let` block, dropped before `else`.
    E2024,
}

/// The edition of a file no manifest covers: 2024 gives `if let` temporaries the shorter life, so
/// no rule reports a guard that is alive only under 2021's rules.
pub const UNRESOLVED_EDITION: Edition = Edition::E2024;

/// The binding facts of one file.
pub struct Bindings {
    tree: Rc<RustTree>,
    scopes: scopes::Scopes,
    by_node: HashMap<u32, usize>,
    temporaries: Vec<Temporary>,
    context: context::Context,
}

impl Bindings {
    /// The facts of the file a view reads, built once and shared by every rule that checks it:
    /// the runner checks one file at a time on a thread, and the view's tree is the file's.
    pub fn shared(view: &View, tree: &Rc<RustTree>) -> Rc<Bindings> {
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            let kept = last.as_ref().filter(|(built, path, _)| Rc::ptr_eq(built, tree) && *path == view.file.path);
            if let Some((_, _, facts)) = kept {
                return facts.clone();
            }
            let facts = Rc::new(Bindings::of(view, tree.clone(), edition_of(view)));
            *last = Some((tree.clone(), view.file.path.clone(), facts.clone()));
            facts
        })
    }

    /// The facts of the file a view reads, `if let` temporaries living by `edition`'s rules.
    pub fn of(view: &View, tree: Rc<RustTree>, edition: Edition) -> Bindings {
        let typer = hints::Typer::new(view);
        let scopes = scopes::collect(view, &typer);
        let known = |node: u32| scopes.hint_read_by(node);
        let temporaries = temporaries::collect(view, &typer, &known, edition);
        let nodes = scopes.list.iter().enumerate();
        let by_node = nodes.map(|(at, binding)| (binding.node, at)).collect();
        Bindings { tree, scopes, by_node, temporaries, context: context::Context::of(view) }
    }

    /// Every binding of the file, in document order.
    pub fn all(&self) -> &[Binding] {
        &self.scopes.list
    }

    /// The binding the identifier of a pattern binds.
    pub fn declared(&self, node: u32) -> Option<&Binding> {
        self.by_node.get(&node).map(|at| &self.scopes.list[*at])
    }

    /// The binding an identifier reads: the last one declared whose scope holds it.
    pub fn resolve(&self, node: u32) -> Option<&Binding> {
        self.scopes.reads.get(&node).map(|at| &self.scopes.list[*at])
    }

    /// Whether the value of a `let` binding is surely alive where a node starts.
    pub fn alive_at(&self, binding: &Binding, node: u32) -> bool {
        let start = self.tree.nodes[node as usize].start;
        binding.live.as_ref().is_some_and(|live| live.covers(start))
    }

    /// The guards no binding holds, in document order.
    pub fn temporaries(&self) -> &[Temporary] {
        &self.temporaries
    }

    /// The innermost function, closure or async block around a node.
    pub fn body(&self, node: u32) -> Option<Body> {
        self.context.body(node)
    }

    /// The body whose thread runs a node: a plain closure is passed over, since it runs where it
    /// is called, but one handed to `spawn_blocking` or a thread is a sync body of its own.
    pub fn runs_in(&self, node: u32) -> Option<Body> {
        self.context.runs_in(node)
    }

    /// The `.await` points of a body: those in it and not in a body nested in it, so an `.await`
    /// in an `async move` block that is returned or spawned is not one of the function's.
    pub fn awaits(&self, body: u32) -> &[u32] {
        self.context.awaits(body)
    }

    /// The innermost loop around a node in its body, and whether the branch holding the node
    /// leaves that loop.
    pub fn in_loop(&self, node: u32) -> Option<LoopContext> {
        self.context.in_loop(node)
    }
}

/// The edition of the file's package.
fn edition_of(view: &View) -> Edition {
    match model_of(view.file).edition() {
        Some("2024") | None => UNRESOLVED_EDITION,
        Some(_) => Edition::E2021,
    }
}

/// The facts built last on a thread, with the tree and path they were built for.
type Built = (Rc<RustTree>, String, Rc<Bindings>);

thread_local! {
    static LAST: RefCell<Option<Built>> = const { RefCell::new(None) };
}
