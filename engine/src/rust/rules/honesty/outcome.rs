//! What a fixed wait in a test is for. A slow machine breaks a test only when the wait gives time to work that runs
//! beside it, and the test then asserts that this work is done.
use super::asserts;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, bound, callee, calls, declaration, receiver};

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
/// Those of them that ask a place outside the test, or the work itself, and not a value that the test made.
const OUTSIDE: &[&str] = &[
    "exists",
    "is_file",
    "is_dir",
    "is_finished",
    "is_completed",
    "has_changed",
    "try_wait",
];
/// Functions that make a value with nothing in it when they get no value to hold.
const MAKES: &[&str] = &[
    "new",
    "default",
    "with_capacity",
    "channel",
    "unbounded_channel",
    "unbounded",
    "sync_channel",
    "bounded",
];
const EMPTY: &[&str] = &["is_none", "is_empty"];
const TRIES: &[&str] = &["try_recv", "recv_timeout", "try_next", "try_iter"];
const COUNTS: &[&str] = &["len", "count", "load"];
/// Starts of a word in the name of a call that puts something where an assertion of absence looks, which the wait
/// then expects to be taken away.
const PUTS: &[&str] = &[
    "push",
    "insert",
    "extend",
    "set",
    "put",
    "add",
    "increment",
    "enqueue",
    "store",
    "write",
    "create",
    "make",
    "touch",
    "save",
    "copy",
    "acquire",
    "submit",
    "append",
    "register",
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
/// Starts of a word in the name of a call that starts work beside the test.
const STARTS: &[&str] = &[
    "spawn",
    "start",
    "launch",
    "serve",
    "server",
    "watch",
    "listen",
    "run",
    "connect",
    "session",
    "subscribe",
    "schedule",
    "background",
    "thread",
    "worker",
    "daemon",
];

/// The variable or field that a chain of calls asks: `cache` of `cache.lock().unwrap()`.
fn asked_node(view: &View, on: u32) -> u32 {
    let mut at = on;
    while let Some(inner) =
        receiver(view, at).filter(|_| arguments(view, at).is_empty() || callee(view, at) == Some("get"))
    {
        at = inner;
    }
    at
}

fn asked<'f>(view: &View<'f>, on: u32) -> &'f str {
    view.text(asked_node(view, on)).trim_start_matches(['&', '*'])
}

/// Whether a value holds nothing yet: `Arc::new(Mutex::new(Vec::new()))`, `AtomicBool::new(false)`, `channel()`.
fn holds_nothing(view: &View, value: u32) -> bool {
    match view.kind(value) {
        "call_expression" => {
            let makes = callee(view, value).is_some_and(|name| MAKES.contains(&name));
            let given = arguments(view, value);
            let sized = matches!(
                callee(view, value),
                Some("with_capacity" | "channel" | "sync_channel" | "bounded")
            );
            makes && (sized || given.iter().all(|part| holds_nothing(view, *part)))
        }
        "macro_invocation" => {
            let text: String = view.text(value).split_whitespace().collect();
            matches!(text.as_str(), "vec![]" | "vec!()" | "vec!{}")
        }
        _ => matches!(view.text(value), "0" | "false" | "None" | "\"\""),
    }
}

/// Whether the test made the asked variable with nothing in it.
fn starts_empty(view: &View, on: u32) -> bool {
    let mut at = asked_node(view, on);
    while view.kind(at) == "reference_expression" || view.kind(at) == "unary_expression" {
        let Some(inner) = view.children(at).last() else {
            return false;
        };
        at = *inner;
    }
    let holder = declaration(view, at, view.text(at)).filter(|_| view.kind(at) == "identifier");
    holder
        .and_then(|holder| view.field(holder, "value"))
        .is_some_and(|value| holds_nothing(view, value))
}

/// The words of a path, in lower case: `file`, `watcher`, `new` of `FileWatcher::new`.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for letter in name.chars() {
        if letter.is_uppercase() || !letter.is_alphanumeric() {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut().filter(|_| letter.is_alphanumeric()) {
            word.extend(letter.to_lowercase());
        }
    }
    words
}

fn names_one_of(name: &str, starts: &[&str]) -> bool {
    words(name)
        .iter()
        .any(|word| starts.iter().any(|start| word.starts_with(start)))
}

/// Whether the test put something where the assertion looks: then its absence is what the wait is for.
fn put_before(view: &View, test: u32, wait: u32, thing: &str) -> bool {
    calls(view, test).into_iter().filter(|call| *call < wait).any(|call| {
        let puts = callee(view, call).is_some_and(|name| names_one_of(name, PUTS));
        let given = arguments(view, call);
        let mut named = receiver(view, call)
            .into_iter()
            .chain(given)
            .map(|part| asked(view, part));
        puts && named.any(|part| part == thing)
    })
}

/// Whether a text names the variable or path, not as a part of a longer name.
fn mentions(text: &str, thing: &str) -> bool {
    let is_part = |letter: Option<char>| letter.is_some_and(|letter| letter.is_alphanumeric() || letter == '_');
    !thing.is_empty()
        && text.match_indices(thing).any(|(at, _)| {
            !is_part(text[..at].chars().next_back()) && !is_part(text[at + thing.len()..].chars().next())
        })
}

struct Wait<'v, 'f> {
    view: &'v View<'f>,
    test: u32,
    at: u32,
    /// Whether an assertion of absence must hold from the start of the test, and not only read like one.
    from_the_start: bool,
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
            "unary_expression" if view.text(condition).starts_with('!') => view
                .children(condition)
                .last()
                .is_some_and(|call| self.asks(*call, ARRIVALS)),
            "call_expression" => self.asks(condition, EMPTY) || self.nothing_received(condition),
            _ => false,
        }
    }

    fn asks(&self, call: u32, names: &[&str]) -> bool {
        let view = self.view;
        let named =
            view.kind(call) == "call_expression" && callee(view, call).is_some_and(|name| names.contains(&name));
        named
            && receiver(view, call).is_some_and(|on| {
                let outside = callee(view, call).is_some_and(|name| OUTSIDE.contains(&name));
                self.received(on)
                    || !self.from_the_start
                    || (outside || starts_empty(view, on)) && !self.was_there(asked(view, on))
            })
    }

    /// Whether the test put something there, or asserted before the wait that something is there.
    fn was_there(&self, thing: &str) -> bool {
        let view = self.view;
        let shape = Wait {
            from_the_start: false,
            ..*self
        };
        let mut earlier = view
            .below(self.test)
            .filter(|node| *node < self.at && asserts(view, *node));
        put_before(view, self.test, self.at, thing)
            || earlier.any(|assertion| !shape.asserts_absence(assertion) && mentions(view.text(assertion), thing))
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
        let name = view
            .field(assertion, "macro")
            .map(|name| view.text(name))
            .unwrap_or_default();
        let list = view
            .children(assertion)
            .iter()
            .find(|part| view.kind(**part) == "token_tree");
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

    /// The assertions that the wait stands before, up to the next step of the test. Past the next wait only those count
    /// that read a value taken between the two.
    fn guarded(&self, waits: &dyn Fn(u32) -> bool) -> Vec<u32> {
        let view = self.view;
        let end = view.nodes[self.at as usize].end;
        let mut found: Vec<u32> = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        let mut waited_again = false;
        for node in view
            .below(self.test)
            .filter(|node| view.nodes[*node as usize].start >= end)
        {
            let step = view.kind(node) == "expression_statement"
                && view
                    .children(node)
                    .first()
                    .is_some_and(|call| view.kind(*call) == "call_expression")
                && !view.below(node).any(|inner| asserts(view, inner));
            let waits_again = view.kind(node) == "call_expression" && waits(node);
            if (waits_again || step) && !found.is_empty() || waits_again && taken.is_empty() {
                break;
            }
            waited_again |= waits_again;
            if view.kind(node) == "let_declaration" && !waited_again {
                taken.extend(
                    view.field(node, "pattern")
                        .map(|pattern| bound(view, pattern))
                        .unwrap_or_default(),
                );
            }
            let reads_taken = || {
                view.below(node)
                    .any(|part| view.kind(part) == "identifier" && taken.iter().any(|name| name == view.text(part)))
            };
            if asserts(view, node) && (!waited_again || reads_taken()) {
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
            let name = view
                .field(call, "function")
                .map(|function| view.text(function))
                .unwrap_or_default();
            names_one_of(name, STARTS)
        };
        let made = calls(view, self.test);
        let after = view.nodes[self.at as usize].end..view.nodes[first as usize].start;
        let writes = |call: &u32| {
            after.contains(&view.nodes[*call as usize].start)
                && resolved(view, *call).is_some_and(|path| WRITES.contains(&path.as_str()))
        };
        made.iter().any(writes)
            && !made
                .iter()
                .any(|call| *call < first && *call != self.at && starts(*call))
    }
}

/// Whether the test can fail because the wait was too short.
pub fn can_be_too_short(view: &View, test: u32, wait: u32, waits: &dyn Fn(u32) -> bool) -> bool {
    let wait = Wait {
        view,
        test,
        at: wait,
        from_the_start: true,
    };
    let guarded = wait.guarded(waits);
    let Some(first) = guarded.first() else { return false };
    guarded.iter().any(|assertion| !wait.asserts_absence(*assertion)) && !wait.only_moves_the_clock(*first)
}
