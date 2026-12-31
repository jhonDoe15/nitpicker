//! Binding facts a Rust rule asks about, built once per file next to its `RustTree` and reached
//! through `View::bindings`: the type the source gives each binding, where the value of a `let`
//! binding is surely alive, the function, closure or async block around a node, and the loop around
//! it. They answer from the source and the crate model; where neither says, a
//! hint is `Unknown` or a fact is absent, and a rule does not report.
mod context;
pub(in crate::rust) mod declared;
mod hints;
mod paths;
pub(in crate::rust) mod scopes;
#[cfg(test)]
mod tests;

pub use context::{Body, LoopContext, is_async};
pub use hints::{Hint, Typer};
pub use paths::{base, head, written_path};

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
}

/// The binding facts of one file.
pub struct Bindings {
    scopes: scopes::Scopes,
    by_node: HashMap<u32, usize>,
    context: context::Context,
}

impl Bindings {
    /// The facts of the file a view reads, built once and shared by every rule that checks it:
    /// the runner checks one file at a time on a thread, and the view's tree is the file's.
    pub fn shared(view: &View, tree: &Rc<RustTree>) -> Rc<Bindings> {
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            let kept = last
                .as_ref()
                .filter(|(built, path, _)| Rc::ptr_eq(built, tree) && *path == view.file.path);
            if let Some((_, _, facts)) = kept {
                return facts.clone();
            }
            let facts = Rc::new(Bindings::of(view));
            *last = Some((tree.clone(), view.file.path.clone(), facts.clone()));
            facts
        })
    }

    fn of(view: &View) -> Bindings {
        let scopes = scopes::collect(view, &hints::Typer::new(view));
        let nodes = scopes.list.iter().enumerate();
        let by_node = nodes.map(|(at, binding)| (binding.node, at)).collect();
        Bindings {
            scopes,
            by_node,
            context: context::Context::of(view),
        }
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

    /// The innermost function, closure or async block around a node.
    pub fn body(&self, node: u32) -> Option<Body> {
        self.context.body(node)
    }

    /// The innermost loop around a node in its body, and whether the branch holding the node
    /// leaves that loop.
    pub fn in_loop(&self, node: u32) -> Option<LoopContext> {
        self.context.in_loop(node)
    }
}

type Built = (Rc<RustTree>, String, Rc<Bindings>);

thread_local! {
    static LAST: RefCell<Option<Built>> = const { RefCell::new(None) };
}
