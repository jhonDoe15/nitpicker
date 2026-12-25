use super::flow::{Flow, waiting};
use super::site::Sites;
use crate::rust::bindings::Bindings;
use crate::rust::rules::per_item::batch::within;
use crate::rust::rules::support::{
    View, arguments, callee, calls, declaration, holder_value, in_test, outer_function, receiver,
};
use std::cell::OnceCell;

const IDLE: &[&str] = &[
    "pool_idle_timeout",
    "http2_keep_alive_timeout",
    "keep_alive_timeout",
    "tcp_user_timeout",
    "quic_max_idle_timeout",
];

const OTHER: &[&str] = &[
    "acquire_timeout",
    "busy_timeout",
    "command_timeout",
    "idle_timeout",
    "keepalive_timeout",
    "lock_timeout",
    "max_idle_timeout",
    "recv_timeout",
    "set_nonblocking_timeout",
    "shutdown_timeout",
    "statement_timeout",
    "wait_timeout",
];

const WAITS: &[&str] = &[
    "accept",
    "acquire",
    "acquire_many",
    "acquire_owned",
    "cancelled",
    "cancelled_owned",
    "changed",
    "closed",
    "ctrl_c",
    "join_next",
    "lock",
    "notified",
    "read_line",
    "recv",
    "recv_many",
    "sleep",
    "sleep_until",
    "tick",
    "wait",
    "wait_with_output",
];

const LAYERS: &[&str] = &["Timeout::new", "TimeoutLayer::new"];
const SOCKETS: &[&str] = &["TcpStream", "UnixStream", "TcpSocket"];
const RACES: &[&str] = &["race", "select", "or", "try_select"];
const SLEEPS: &[&str] = &["sleep", "Sleep", "timeout", "Timer", "Delay", "deadline", "interval"];
const ADDS: &[&str] = &["spawn", "push", "push_back"];
const ALIVE: &[&str] = &["http2_keep_alive_interval", "keep_alive_while_idle"];

pub fn named(name: &str) -> bool {
    (name.starts_with("timeout") || name.ends_with("_timeout")) && !IDLE.contains(&name)
}

fn waits_with_a_limit(name: &str) -> bool {
    (name.contains("timeout") || name.contains("deadline")) && !IDLE.contains(&name)
}

fn off(view: &View, call: u32) -> bool {
    matches!(arguments(view, call).as_slice(), [only] if view.text(*only) == "None")
}

fn on_a_socket(view: &View, call: u32) -> bool {
    let path = view.field(call, "function").map_or("", |function| view.text(function));
    path.rsplit_once("::").is_some_and(|(owner, _)| SOCKETS.iter().any(|socket| owner.ends_with(socket)))
}

fn only_waits(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "call_expression" => callee(view, node).is_some_and(|name| WAITS.contains(&name)) || on_a_socket(view, node),
        "reference_expression" | "parenthesized_expression" | "await_expression" => {
            view.children(node).last().is_some_and(|inner| only_waits(view, *inner))
        }
        _ => false,
    }
}

fn select(view: &View, node: u32) -> bool {
    let name = view.field(node, "macro").map_or("", |name| view.text(name));
    view.kind(node) == "macro_invocation" && name.ends_with("select")
}

fn raced(view: &View, node: u32) -> bool {
    let race = select(view, node)
        || view.kind(node) == "call_expression" && callee(view, node).is_some_and(|name| RACES.contains(&name));
    race && SLEEPS.iter().any(|word| view.text(node).contains(word))
}

fn waits_for_something_else(view: &View, select: u32) -> bool {
    let branches: Vec<u32> = view.below(select).filter(|branch| view.kind(*branch) == "select_branch").collect();
    let future = |branch: &u32| view.field(*branch, "future").or_else(|| view.field(*branch, "pattern"));
    !branches.is_empty() && branches.iter().all(|branch| future(branch).is_some_and(|node| only_waits(view, node)))
}

fn root_of(view: &View, call: u32) -> u32 {
    let mut root = call;
    while let Some(inner) = receiver(view, root) {
        root = inner;
    }
    root
}

fn statement(view: &View, node: u32) -> u32 {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "block") {
        at = outer;
    }
    at
}

pub struct Limits<'l, 'v, 'f> {
    pub view: &'v View<'f>,
    pub bindings: &'l Bindings,
    pub sites: &'l Sites<'v, 'f>,
    written: OnceCell<Vec<u32>>,
}

impl<'l, 'v, 'f> Limits<'l, 'v, 'f> {
    pub fn of(view: &'v View<'f>, bindings: &'l Bindings, sites: &'l Sites<'v, 'f>) -> Self {
        Self { view, bindings, sites, written: OnceCell::new() }
    }

    fn on_another_client(&self, limit: u32, own: u32) -> bool {
        let view = self.view;
        let made = |node: u32| view.kind(node) == "call_expression" && self.sites.site(node).is_some();
        let root = root_of(view, limit);
        let start = match self.bindings.resolve(root) {
            Some(binding) => view.field(binding.holder, "value").map(|value| root_of(view, value)),
            None => Some(root),
        };
        start.is_some_and(|start| start != own && made(start)) && !within(view, statement(view, limit), own)
    }

    fn limits_requests(&self, call: u32) -> bool {
        let view = self.view;
        if callee(view, call) == Some("new") {
            let owner = view.field(call, "function").map_or("", |function| view.text(function));
            return LAYERS.iter().any(|layer| owner.ends_with(layer));
        }
        let Some(name) = callee(view, call).filter(|name| named(name) && !OTHER.contains(name)) else { return false };
        if receiver(view, call).is_some() {
            return !off(view, call);
        }
        let given = arguments(view, call);
        let waits = given.len() > 1 && given.iter().skip(1).any(|given| only_waits(view, *given));
        !on_a_socket(view, call) && !(waits && matches!(name, "timeout" | "timeout_at"))
    }

    fn reaches(&self, limit: u32, own: u32) -> bool {
        receiver(self.view, limit).is_none() || !self.on_another_client(limit, own)
    }

    fn all_written(&self) -> Vec<u32> {
        let view = self.view;
        let limits = view.all().filter(|node| match view.kind(*node) {
            "call_expression" => self.limits_requests(*node),
            "macro_invocation" => {
                select(view, *node) && view.text(*node).contains("sleep") && !waits_for_something_else(view, *node)
            }
            _ => false,
        });
        limits.filter(|node| !in_test(view, *node)).collect()
    }

    pub fn somewhere(&self, own: u32) -> bool {
        self.written.get_or_init(|| self.all_written()).iter().any(|limit| self.reaches(*limit, own))
    }

    pub fn beside(&self, flow: &Flow) -> bool {
        calls(self.view, flow.scope).into_iter().any(|call| {
            receiver(self.view, call).is_some() && self.limits_requests(call) && self.reaches(call, flow.site)
        })
    }

    pub fn around(&self, flow: &Flow) -> bool {
        let view = self.view;
        view.below(flow.scope).any(|node| {
            let limit = view.kind(node) == "call_expression"
                && callee(view, node).is_some_and(waits_with_a_limit)
                && !off(view, node);
            (limit || raced(view, node)) && flow.touched(node)
        })
    }

    pub fn kept_alive(&self, flow: &Flow) -> bool {
        flow.called_on(ALIVE).is_some()
    }
}

fn collected(view: &View, name: u32) -> Vec<u32> {
    let Some(holder) = declaration(view, name, view.text(name)) else { return Vec::new() };
    let value = holder_value(view, holder);
    let made = value
        .into_iter()
        .flat_map(|value| calls(view, value).into_iter().filter(move |call| waiting(view, value, *call)));
    let scope = outer_function(view, name).map(|item| calls(view, item)).unwrap_or_default();
    let added = scope.into_iter().filter(|call| {
        callee(view, *call).is_some_and(|added| ADDS.contains(&added))
            && receiver(view, *call).is_some_and(|on| view.text(on) == view.text(name))
    });
    made.chain(added.flat_map(|call| calls(view, call))).collect()
}

pub fn wrapped(view: &View) -> Vec<String> {
    let mut found = Vec::new();
    for node in view.all() {
        let limit = view.kind(node) == "call_expression" && callee(view, node).is_some_and(waits_with_a_limit);
        if (limit || raced(view, node)) && !in_test(view, node) {
            let names = view.below(node).filter(|name| view.kind(*name) == "identifier");
            let held = names.flat_map(|name| collected(view, name));
            let limited = calls(view, node).into_iter().chain(held);
            found.extend(limited.filter_map(|call| callee(view, call)).map(str::to_string));
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}
