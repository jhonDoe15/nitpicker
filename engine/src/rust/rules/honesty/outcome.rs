//! What a fixed wait in a test is for. A slow machine breaks a test only when the wait gives time to work that runs
//! beside it, and the test then asserts that this work is done.
use super::asserts;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, callee, calls, receiver};

/// Calls that ask for something which work running beside the test brings about.
const ARRIVALS: &[&str] = &[
    "exists",
    "is_file",
    "is_dir",
    "contains",
    "contains_key",
    "is_some",
    "is_finished",
    "is_completed",
    "has_changed",
    "load",
    "try_wait",
];
const EMPTY: &[&str] = &["is_none", "is_empty"];
const TRIES: &[&str] = &["try_recv", "recv_timeout", "try_next", "try_iter"];
const COUNTS: &[&str] = &["len", "count", "load"];
/// Calls that put something where an assertion of absence looks, which the wait then expects to be taken away.
const PUTS: &[&str] = &[
    "push",
    "push_back",
    "push_front",
    "insert",
    "extend",
    "set",
    "put",
    "add",
    "enqueue",
    "store",
    "write",
    "create",
    "create_dir",
    "create_dir_all",
    "submit",
];
const WRITES: &[&str] = &[
    "std::fs::write",
    "std::fs::remove_file",
    "std::fs::remove_dir",
    "std::fs::remove_dir_all",
    "std::fs::create_dir",
    "std::fs::create_dir_all",
    "std::fs::rename",
    "std::fs::copy",
    "std::fs::File::create",
];
/// Words in the name of a call that starts work beside the test.
const STARTS: &[&str] = &[
    "spawn", "start", "launch", "serve", "server", "watch", "listen", "run", "connect", "session", "subscribe",
    "schedule", "background", "thread", "worker", "daemon", "status",
];

/// The variable or field that a chain of calls asks: `cache` of `cache.lock().unwrap()`.
fn asked<'f>(view: &View<'f>, on: u32) -> &'f str {
    let mut at = on;
    while let Some(inner) = receiver(view, at).filter(|_| arguments(view, at).is_empty() || callee(view, at) == Some("get")) {
        at = inner;
    }
    view.text(at).trim_start_matches(['&', '*'])
}

/// Whether the test put something where the assertion looks: then its absence is what the wait is for.
fn put_before(view: &View, test: u32, wait: u32, thing: &str) -> bool {
    calls(view, test).into_iter().filter(|call| *call < wait).any(|call| {
        let puts = callee(view, call).is_some_and(|name| PUTS.contains(&name));
        let given = arguments(view, call);
        let mut named = receiver(view, call).into_iter().chain(given).map(|part| asked(view, part));
        puts && named.any(|part| part == thing)
    })
}

struct Wait<'v, 'f> {
    view: &'v View<'f>,
    test: u32,
    at: u32,
}

impl Wait<'_, '_> {
    /// Whether a condition holds as long as nothing has happened yet.
    fn absent(&self, condition: u32) -> bool {
        let view = self.view;
        match view.kind(condition) {
            "parenthesized_expression" => view.children(condition).first().is_some_and(|only| self.absent(*only)),
            "binary_expression" if matches!(view.marks(condition), "&&" | "||") => {
                view.children(condition).iter().all(|side| self.absent(*side))
            }
            "unary_expression" if view.text(condition).starts_with('!') => {
                view.children(condition).last().is_some_and(|call| self.asks(*call, ARRIVALS))
            }
            "call_expression" => self.asks(condition, EMPTY) || self.nothing_received(condition),
            _ => false,
        }
    }

    fn asks(&self, call: u32, names: &[&str]) -> bool {
        let view = self.view;
        let named = view.kind(call) == "call_expression" && callee(view, call).is_some_and(|name| names.contains(&name));
        named
            && receiver(view, call).is_some_and(|on| {
                self.received(on) || !put_before(view, self.test, self.at, asked(view, on))
            })
    }

    fn received(&self, on: u32) -> bool {
        self.view.kind(on) == "call_expression" && callee(self.view, on).is_some_and(|name| TRIES.contains(&name))
    }

    fn nothing_received(&self, call: u32) -> bool {
        callee(self.view, call) == Some("is_err") && receiver(self.view, call).is_some_and(|on| self.received(on))
    }

    /// Whether an assertion says that something has not happened.
    fn asserts_absence(&self, assertion: u32) -> bool {
        let view = self.view;
        let name = view.field(assertion, "macro").map(|name| view.text(name)).unwrap_or_default();
        let list = view.children(assertion).iter().find(|part| view.kind(**part) == "token_tree");
        let given = list.map(|list| view.children(*list)).unwrap_or_default();
        match (name.rsplit("::").next().unwrap_or(name), given) {
            ("assert", [condition, ..]) => self.absent(*condition),
            ("assert_eq", [one, other, ..]) => {
                let zero = |side: u32| view.text(side) == "0";
                let counted = |side: u32| self.asks(side, COUNTS);
                zero(*one) && counted(*other) || zero(*other) && counted(*one)
            }
            _ => false,
        }
    }

    /// The assertions that the wait stands before, up to the next step of the test or the next wait.
    fn guarded(&self, waits: &dyn Fn(u32) -> bool) -> Vec<u32> {
        let view = self.view;
        let end = view.nodes[self.at as usize].end;
        let mut found: Vec<u32> = Vec::new();
        for node in view.below(self.test).filter(|node| view.nodes[*node as usize].start >= end) {
            let step = view.kind(node) == "expression_statement"
                && view.children(node).first().is_some_and(|call| view.kind(*call) == "call_expression")
                && !view.below(node).any(|inner| asserts(view, inner));
            if view.kind(node) == "call_expression" && waits(node) || step && !found.is_empty() {
                break;
            }
            if asserts(view, node) {
                found.push(node);
            }
        }
        found
    }

    /// Whether the test itself writes the files that it asserts on, after the wait and with nothing running beside it:
    /// the wait only moves the clock.
    fn only_moves_the_clock(&self, first: u32) -> bool {
        let view = self.view;
        let starts = |call: u32| {
            let name = view.field(call, "function").map(|function| view.text(function).to_lowercase());
            name.is_some_and(|name| STARTS.iter().any(|word| name.contains(word)))
        };
        let made = calls(view, self.test);
        let after = view.nodes[self.at as usize].end..view.nodes[first as usize].start;
        let writes = |call: &u32| {
            after.contains(&view.nodes[*call as usize].start)
                && resolved(view, *call).is_some_and(|path| WRITES.contains(&path.as_str()))
        };
        made.iter().any(writes) && !made.iter().any(|call| *call < first && *call != self.at && starts(*call))
    }
}

/// Whether the test can fail because the wait was too short.
pub fn can_be_too_short(view: &View, test: u32, wait: u32, waits: &dyn Fn(u32) -> bool) -> bool {
    let wait = Wait { view, test, at: wait };
    let guarded = wait.guarded(waits);
    let Some(first) = guarded.first() else { return false };
    guarded.iter().any(|assertion| !wait.asserts_absence(*assertion)) && !wait.only_moves_the_clock(*first)
}
