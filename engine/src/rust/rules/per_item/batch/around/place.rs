use crate::rust::rules::crates::model_of;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::batch::varies;
use crate::rust::rules::per_item::graph::called;
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::per_item::shape::deferred::in_package;
use crate::rust::rules::per_item::shape::{walked, within};
use crate::rust::rules::support::{View, arguments, callee, calls, outer_function, receiver};

const ONE_OFF: &[&str] = &[
    "migrate",
    "migrates",
    "migration",
    "migrations",
    "seed",
    "seeds",
    "populate",
    "bootstrap",
    "backfill",
    "fixture",
    "fixtures",
    "setup",
    "init",
    "initialize",
    "schema",
    "schemas",
    "table",
    "tables",
    "column",
    "columns",
    "config",
    "cfg",
    "configs",
    "configuration",
    "settings",
    "args",
    "upgrade",
    "repair",
    "restore",
    "install",
    "stamp",
    "catalog",
    "lock",
    "locked",
];
const ON_PURPOSE: &[&str] = &["per_row", "per_item", "one_by_one", "fallback", "individually"];
const SWALLOWS: &[&str] = &[
    "ok",
    "is_ok",
    "is_err",
    "unwrap_or",
    "unwrap_or_else",
    "unwrap_or_default",
];
const FOR_TESTS: &[&str] = &["test", "tests", "testing", "mock", "mocks"];
const ADMIN: &[&str] = &["owner", "owners", "admin", "admins", "administrators", "role", "roles"];
const OPENS: &[&str] = &[
    "get",
    "acquire",
    "connection",
    "connect",
    "conn",
    "get_conn",
    "get_connection",
    "begin",
    "prepare",
];

fn any_word(text: &str, words: &[&str]) -> bool {
    let mut lowered = String::new();
    for letter in text.chars() {
        if letter.is_ascii_uppercase() {
            lowered.push('_');
        }
        lowered.push(letter.to_ascii_lowercase());
    }
    lowered
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .any(|part| words.contains(&part))
}

fn within_crate(view: &View) -> Vec<String> {
    let inside = in_package(view.file).1.with_extension("");
    inside
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect()
}

pub fn one_off(view: &View, node: u32) -> bool {
    let function = outer_function(view, node).and_then(|function| view.field(function, "name"));
    let passes = ["for_expression", "while_expression", "closure_expression"];
    let walked = passes.contains(&view.kind(node)).then(|| walked(view, node)).flatten();
    let named = within_crate(view)
        .iter()
        .any(|part| any_word(part, ONE_OFF) || any_word(part, FOR_TESTS));
    named
        || function.is_some_and(|name| {
            any_word(view.text(name), ONE_OFF) || ON_PURPOSE.iter().any(|words| view.text(name).contains(words))
        })
        || walked.is_some_and(|walked| any_word(view.text(walked), ONE_OFF) || any_word(view.text(walked), ADMIN))
}

fn only_sqlite(view: &View, library: &str) -> bool {
    let model = model_of(view.file);
    let enabled = |name: &str| {
        model
            .dependency(library)
            .is_some_and(|found| found.features.iter().any(|feature| feature.contains(name)))
    };
    enabled("sqlite") && !enabled("postgres") && !enabled("mysql")
}

pub fn embedded(view: &View) -> bool {
    let named = |text: &str| text.to_ascii_lowercase().contains("sqlite");
    named(&view.file.path)
        || named(&view.file.text)
        || ["sqlx", "diesel", "sea-orm"]
            .iter()
            .any(|library| only_sqlite(view, library))
}

pub fn passed_on(view: &View, call: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "try_expression" => return true,
            "await_expression" | "field_expression" | "parenthesized_expression" => {}
            "call_expression" if view.field(outer, "function") == Some(at) => match callee(view, outer) {
                Some("unwrap" | "expect") => return true,
                Some(name) if SWALLOWS.contains(&name) => return false,
                _ => {}
            },
            _ => return false,
        }
        at = outer;
    }
    false
}

pub fn returned(view: &View, function: u32, call: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "await_expression" | "field_expression" | "call_expression" => {}
            "return_expression" => return true,
            "block" => return view.parent(outer) == Some(function) && view.children(outer).last() == Some(&at),
            _ => return false,
        }
        at = outer;
    }
    false
}

fn awaited(view: &View, node: u32) -> Option<u32> {
    let mut at = *view.children(node).first()?;
    while view.kind(at) == "call_expression" && matches!(callee(view, at), Some("instrument" | "boxed")) {
        at = receiver(view, at)?;
    }
    Some(at)
}

fn boxed(view: &View, call: u32) -> u32 {
    let pins = view
        .field(call, "function")
        .is_some_and(|function| view.text(function).ends_with("Box::pin"));
    arguments(view, call).first().copied().filter(|_| pins).unwrap_or(call)
}

fn bare<'f>(view: &View<'f>, given: u32) -> &'f str {
    view.text(given)
        .trim_start_matches("&mut ")
        .trim_start_matches(['&', '*'])
}

/// What a call has beside it in a function or loop: other work that is waited for, or given the same value.
struct Beside<'v, 'f> {
    view: &'v View<'f>,
    scope: u32,
    call: u32,
    ends: [Option<&'f str>; 2],
}

impl<'v, 'f> Beside<'v, 'f> {
    fn of(view: &'v View<'f>, scope: u32, call: u32) -> Self {
        let own = arguments(view, call).into_iter();
        let own: Vec<&str> = own
            .filter(|given| !varies(view, scope, *given))
            .map(|given| bare(view, given))
            .collect();
        let ends = [own.first().copied(), own.last().copied()];
        Self {
            view,
            scope,
            call,
            ends,
        }
    }

    fn given_the_same(&self, other: u32) -> bool {
        arguments(self.view, other)
            .into_iter()
            .any(|given| self.ends.contains(&Some(bare(self.view, given))) && !varies(self.view, self.scope, given))
    }

    fn blocking(&self, other: u32) -> Option<Option<String>> {
        let view = self.view;
        let waits = view
            .parent(other)
            .is_some_and(|outer| view.kind(outer) == "await_expression");
        let apart = !within(view, other, self.call) && !within(view, self.call, other) && !waits;
        (apart && self.given_the_same(other) && library(view, other).is_none())
            .then(|| called(view, other).map(Some))
            .flatten()
    }

    fn waiting(&self, node: u32) -> Option<Option<String>> {
        let view = self.view;
        let Some(other) = awaited(view, node) else {
            return Some(None);
        };
        let other = boxed(view, other);
        let itself = within(view, other, self.call) || within(view, self.call, node);
        let is_call = view.kind(other) == "call_expression";
        let opens = callee(view, other).is_some_and(|name| OPENS.contains(&name));
        let queries = is_call && (opens || library(view, other).is_some());
        (!itself && !queries).then(|| is_call.then(|| methods::called(view, other)).flatten())
    }

    fn waits(&self) -> impl Iterator<Item = u32> {
        let view = self.view;
        let pulls = view.field(self.scope, "condition");
        view.below(self.scope)
            .filter(move |node| view.kind(*node) == "await_expression")
            .filter(move |node| pulls.is_none_or(|pulls| !within(view, pulls, *node)))
    }
}

pub fn other_work(view: &View, scope: u32, call: u32) -> Vec<Option<String>> {
    let beside = Beside::of(view, scope, call);
    let blocking = calls(view, scope)
        .into_iter()
        .filter_map(|other| beside.blocking(other));
    blocking
        .chain(beside.waits().filter_map(|node| beside.waiting(node)))
        .collect()
}

/// The first node of the function that is other work for the call.
pub fn first_other_work(view: &View, function: u32, call: u32) -> Option<u32> {
    let beside = Beside::of(view, function, call);
    let waiting = beside.waits().find(|node| beside.waiting(*node).is_some());
    waiting.or_else(|| {
        let others = calls(view, function);
        others.into_iter().find(|other| beside.blocking(*other).is_some())
    })
}

/// Whether a node that is other work for one call of the function is so for this call too.
pub fn is_other_work(view: &View, function: u32, call: u32, node: u32) -> bool {
    let beside = Beside::of(view, function, call);
    if view.kind(node) == "await_expression" {
        beside.waiting(node).is_some()
    } else {
        beside.blocking(node).is_some()
    }
}
