//! How the result of a call is thrown away, followed from the call up through the methods that hand it on.
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};

/// Methods that hand the result on: what becomes of it is decided further up.
const HANDING: &[&str] = &["ok", "map", "map_err", "inspect_err", "context", "with_context"];
/// Methods whose closure may tell somebody of the error before it is handed on.
const TELLING: &[&str] = &["map", "map_err", "inspect_err", "context", "with_context"];
const SPAWNERS: &[&str] = &[
    "tokio::spawn",
    "tokio::task::spawn",
    "tokio::task::spawn_blocking",
    "tokio::task::spawn_local",
    "std::thread::spawn",
    "thread::spawn",
    "task::spawn",
];

pub struct Dropped {
    /// Where the statement that drops the result starts.
    pub at: u32,
    pub awaited: bool,
    /// The call is what a task nobody keeps runs, so it needs no `.await` to run.
    pub spawned: bool,
}

impl Dropped {
    /// Whether the dropped value is the result itself: a future not awaited is not one.
    pub fn awaits_fit(&self, asynchronous: bool) -> bool {
        self.spawned || self.awaited == asynchronous
    }
}

/// The statement a node ends: the node itself where it is the last expression of a block.
fn statement(view: &View, node: u32) -> u32 {
    view.parent(node)
        .filter(|holder| view.kind(*holder) == "expression_statement")
        .unwrap_or(node)
}

fn empty(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "block" => view.children(node).is_empty(),
        "unit_expression" => true,
        _ => false,
    }
}

fn closure_body(view: &View, call: u32) -> Option<u32> {
    let closure = *arguments(view, call).first()?;
    view.field(closure, "body")
        .filter(|_| view.kind(closure) == "closure_expression")
}

/// Whether a closure does something besides wrapping the error: a macro, a method or a function, not only a
/// constructor such as `Error::Io(..)`.
fn tells(view: &View, body: u32) -> bool {
    view.below(body).any(|node| match view.kind(node) {
        "macro_invocation" => true,
        "call_expression" => callee(view, node).is_some_and(|name| !name.starts_with(char::is_uppercase)),
        "assignment_expression" | "compound_assignment_expr" => true,
        _ => false,
    })
}

/// Whether `or_else(|_| Ok(()))` answers success in place of the error.
fn answers_success(view: &View, call: u32) -> bool {
    let Some(closure) = arguments(view, call).first().copied() else {
        return false;
    };
    let text: String = view
        .text(closure)
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect();
    let Some(rest) = text.strip_prefix("|_") else {
        return false;
    };
    rest.split_once('|')
        .is_some_and(|(_, body)| body == "Ok(())" || body == "{Ok(())}")
}

/// Whether the name a `let` or an assignment gives the value is never read.
fn unread(view: &View, holder: u32, pattern: Option<u32>) -> bool {
    let Some(pattern) = pattern else {
        return view.marks(holder).split(' ').any(|mark| mark == "_");
    };
    let name = view.text(pattern);
    if name == "_" {
        return true;
    }
    let Some(function) =
        outer_function(view, holder).filter(|_| view.kind(pattern) == "identifier" && name.starts_with('_'))
    else {
        return false;
    };
    !view
        .below(function)
        .any(|node| node != pattern && view.kind(node) == "identifier" && view.text(node) == name)
}

/// Whether nothing keeps the value of an expression: `let _ =`, `_ =`, a `_name` nobody reads or `drop(..)`.
fn let_go(view: &View, value: u32) -> Option<u32> {
    let holder = view.parent(value)?;
    match view.kind(holder) {
        "let_declaration" if view.field(holder, "value") == Some(value) => {
            unread(view, holder, view.field(holder, "pattern")).then_some(holder)
        }
        "assignment_expression" if view.field(holder, "right") == Some(value) => {
            let left = view.field(holder, "left");
            left.map_or_else(|| view.marks(holder).contains('_'), |left| view.text(left) == "_")
                .then(|| statement(view, holder))
        }
        "arguments" => {
            let call = view.parent(holder)?;
            let drops = callee(view, call) == Some("drop") && receiver(view, call).is_none();
            drops.then(|| statement(view, call))
        }
        _ => None,
    }
}

/// The arm of a `match` that takes every error is empty.
fn silent_arm(view: &View, matched: u32) -> bool {
    let Some(block) = view.field(matched, "body") else {
        return false;
    };
    let arms: Vec<u32> = view
        .children(block)
        .iter()
        .copied()
        .filter(|arm| view.kind(*arm) == "match_arm")
        .collect();
    let pattern = |arm: u32| {
        view.field(arm, "pattern")
            .map(|pattern| view.text(pattern).split_whitespace().collect::<String>())
            .unwrap_or_default()
    };
    let succeeds = arms.iter().any(|arm| pattern(*arm).starts_with("Ok("));
    succeeds
        && arms.iter().any(|arm| {
            let written = pattern(*arm);
            let all = written == "_"
                || written
                    .strip_prefix("Err(")
                    .and_then(|rest| rest.strip_suffix(')'))
                    .is_some_and(|name| name.starts_with('_') || name == "..");
            all && view.field(*arm, "value").is_some_and(|value| empty(view, value))
        })
}

/// An `if` that does nothing with the failure it tests for.
fn idle_if(view: &View, condition: u32) -> Option<u32> {
    let holder = view
        .parent(condition)
        .filter(|holder| view.kind(*holder) == "if_expression")?;
    let idle = view
        .field(holder, "consequence")
        .is_some_and(|block| empty(view, block))
        && view.field(holder, "alternative").is_none();
    idle.then(|| statement(view, holder))
}

/// The call that spawns a task nobody keeps, when `node` is what it is given.
fn spawn_of(view: &View, node: u32) -> Option<u32> {
    let list = view.parent(node).filter(|list| view.kind(*list) == "arguments")?;
    let call = view.parent(list)?;
    let function = view.field(call, "function")?;
    if receiver(view, call).is_some() || !SPAWNERS.contains(&view.text(function)) {
        return None;
    }
    let outer = view.parent(call)?;
    if view.kind(outer) == "expression_statement" {
        Some(outer)
    } else {
        let_go(view, call)
    }
}

/// The task nobody keeps that returns the value of `node`: the call itself, the last expression of its `async` block
/// or closure, or with `?` anywhere in it.
fn task(view: &View, node: u32, tried: bool) -> Option<u32> {
    if let Some(spawn) = spawn_of(view, node) {
        return Some(spawn);
    }
    let mut at = node;
    loop {
        let holder = view.parent(at)?;
        match view.kind(holder) {
            "async_block" | "closure_expression" => return spawn_of(view, holder),
            "function_item" => return None,
            "block" if !tried && view.children(holder).last() != Some(&at) => return None,
            "block" => {}
            _ if tried => {}
            _ => return None,
        }
        at = holder;
    }
}

/// How the result of the call `call` is dropped, if it is.
pub fn dropped(view: &View, call: u32) -> Option<Dropped> {
    let (mut at, mut awaited, mut discarded) = (call, false, false);
    let found = |at: u32, awaited: bool| {
        Some(Dropped {
            at,
            awaited,
            spawned: false,
        })
    };
    loop {
        let holder = view.parent(at)?;
        match view.kind(holder) {
            "await_expression" => {
                at = holder;
                awaited = true;
            }
            "field_expression" => {
                let method = view
                    .parent(holder)
                    .filter(|method| view.kind(*method) == "call_expression")?;
                let name = callee(view, method)?;
                let body = closure_body(view, method);
                match name {
                    "unwrap_or"
                        if arguments(view, method)
                            .first()
                            .is_some_and(|value| view.text(*value) == "()") =>
                    {
                        discarded = true
                    }
                    "unwrap_or_default" => discarded = true,
                    "unwrap_or_else" if body.is_some_and(|body| empty(view, body)) => discarded = true,
                    "is_err" => return idle_if(view, method).and_then(|at| found(at, awaited)),
                    "or_else" if answers_success(view, method) => return found(statement(view, method), awaited),
                    _ if !HANDING.contains(&name) => return None,
                    _ if TELLING.contains(&name) && body.is_some_and(|body| tells(view, body)) => return None,
                    _ => discarded |= name == "ok",
                }
                at = method;
            }
            "try_expression" => {
                return task(view, holder, true).map(|at| Dropped {
                    at,
                    awaited,
                    spawned: true,
                });
            }
            "expression_statement" if discarded => return found(holder, awaited),
            "match_expression" if view.field(holder, "value") == Some(at) => {
                return silent_arm(view, holder).then(|| Dropped {
                    at: statement(view, holder),
                    awaited,
                    spawned: false,
                });
            }
            "let_condition" if view.field(holder, "value") == Some(at) => {
                let pattern: String = view
                    .field(holder, "pattern")
                    .map(|pattern| view.text(pattern).split_whitespace().collect())
                    .unwrap_or_default();
                let unnamed = pattern
                    .strip_prefix("Err(")
                    .is_some_and(|rest| rest.starts_with('_') || rest.starts_with(".."));
                return idle_if(view, holder)
                    .filter(|_| unnamed)
                    .and_then(|at| found(at, awaited));
            }
            _ => {
                if let Some(at) = let_go(view, at) {
                    return found(at, awaited);
                }
                return task(view, at, false).map(|at| Dropped {
                    at,
                    awaited,
                    spawned: true,
                });
            }
        }
    }
}
