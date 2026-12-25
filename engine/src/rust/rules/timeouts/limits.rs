use super::flow::{BODIES, Covered, Flow, Reach, Values, holds};
use super::site::Sites;
use crate::rust::bindings::Bindings;
use crate::rust::rules::per_item::batch::within;
use crate::rust::rules::support::{View, arguments, callee, calls, in_test, receiver};
use std::cell::OnceCell;
use std::collections::HashSet;
use std::rc::Rc;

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
const TIMERS: &[&str] = &["sleep", "Sleep", "Timer", "Delay", "delay_for", "interval"];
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
    path.rsplit_once("::")
        .is_some_and(|(owner, _)| SOCKETS.iter().any(|socket| owner.ends_with(socket)))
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

fn futures(view: &View, select: u32) -> Vec<u32> {
    let branches = view
        .below(select)
        .filter(|branch| view.kind(*branch) == "select_branch");
    let future = |branch: u32| view.field(branch, "future").or_else(|| view.field(branch, "pattern"));
    branches.filter_map(future).collect()
}

fn names_a_timer(text: &str) -> bool {
    SLEEPS.iter().any(|word| text.contains(word))
}

fn starts_a_timer(view: &View, value: u32) -> bool {
    let mut open = vec![value];
    while let Some(node) = open.pop().filter(|node| !BODIES.contains(&view.kind(*node))) {
        let path = view.field(node, "function").map_or("", |path| view.text(path));
        if view.kind(node) == "call_expression" && TIMERS.iter().any(|word| path.contains(word)) {
            return true;
        }
        open.extend(view.children(node));
    }
    false
}

fn waits_for_something_else(view: &View, select: u32) -> bool {
    let futures = futures(view, select);
    !futures.is_empty() && futures.iter().all(|future| only_waits(view, *future))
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
    pub values: &'l Values,
    pub covered: &'l HashSet<u32>,
    written: OnceCell<Vec<u32>>,
}

impl<'l, 'v, 'f> Limits<'l, 'v, 'f> {
    pub fn of(view: &'v View<'f>, sites: &'l Sites<'v, 'f>, under: &'l Under) -> Self {
        let Under {
            bindings,
            values,
            covered,
        } = under;
        Self {
            view,
            bindings,
            sites,
            values,
            covered,
            written: OnceCell::new(),
        }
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
        let Some(name) = callee(view, call).filter(|name| named(name) && !OTHER.contains(name)) else {
            return false;
        };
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
        self.written
            .get_or_init(|| self.all_written())
            .iter()
            .any(|limit| self.reaches(*limit, own))
    }

    pub fn beside(&self, flow: &Flow) -> bool {
        calls(self.view, flow.scope).into_iter().any(|call| {
            receiver(self.view, call).is_some() && self.limits_requests(call) && self.reaches(call, flow.site)
        })
    }

    pub fn passed_on(&self, flow: &Flow) -> bool {
        flow.given_to()
            .into_iter()
            .any(|(call, at)| !self.stays_unlimited_in(call, at))
    }

    fn stays_unlimited_in(&self, call: u32, at: usize) -> bool {
        let view = self.view;
        let Some(name) = callee(view, call) else { return false };
        let functions = view.all().filter(|item| view.kind(*item) == "function_item");
        let mut same = functions.filter(|item| view.field(*item, "name").is_some_and(|own| view.text(own) == name));
        let (Some(item), None) = (same.next(), same.next()) else {
            return false;
        };
        let taken = view
            .field(item, "parameters")
            .map(|list| view.children(list))
            .unwrap_or_default();
        let taken = taken.iter().filter(|one| view.kind(**one) == "parameter").nth(at);
        let Some(taken) = taken
            .and_then(|one| view.field(*one, "pattern"))
            .map(|one| view.text(one))
        else {
            return false;
        };
        let given = |call: u32| {
            let named = arguments(view, call)
                .into_iter()
                .map(|given| view.text(given).trim_start_matches("&mut "));
            !holds(view, call) && named.into_iter().any(|name| name == taken)
        };
        !waits_with_a_limit(view.text(item)) && !calls(view, item).into_iter().any(given)
    }

    pub fn kept_alive(&self, flow: &Flow) -> bool {
        flow.called_on(ALIVE).is_some()
    }
}

pub struct Under {
    bindings: Rc<Bindings>,
    values: Values,
    pub covered: HashSet<u32>,
}

impl Under {
    pub fn of(view: &View) -> Under {
        let bindings = view.bindings();
        let values = Values::of(view, &bindings);
        let regions = view
            .all()
            .flat_map(|node| limited(view, &bindings, &values, node))
            .collect();
        let covered = Covered::of(view, &bindings, &values, regions);
        Under {
            bindings,
            values,
            covered,
        }
    }
}

fn timer(view: &View, bindings: &Bindings, values: &Values, node: u32) -> bool {
    names_a_timer(view.text(node))
        || view
            .below(node)
            .filter_map(|name| bindings.resolve(name))
            .any(|binding| {
                let kind = view.field(binding.holder, "type").map_or("", |kind| view.text(kind));
                TIMERS.iter().any(|word| kind.contains(word))
                    || values
                        .taken(binding.node)
                        .iter()
                        .any(|value| starts_a_timer(view, *value))
            })
}

pub fn may_limit(view: &View) -> bool {
    let timers = names_a_timer(&view.file.text);
    view.all().any(|node| match view.kind(node) {
        "call_expression" => {
            callee(view, node).is_some_and(|name| waits_with_a_limit(name) || timers && RACES.contains(&name))
        }
        _ => timers && select(view, node),
    })
}

fn limited(view: &View, bindings: &Bindings, values: &Values, node: u32) -> Vec<(u32, Reach)> {
    let timed = |future: &u32| timer(view, bindings, values, *future);
    if select(view, node) {
        let futures = futures(view, node);
        let raced = futures.iter().any(timed);
        return futures
            .into_iter()
            .filter(|_| raced)
            .map(|future| (future, Reach::Under))
            .collect();
    }
    let Some(name) = callee(view, node).filter(|_| view.kind(node) == "call_expression") else {
        return Vec::new();
    };
    let limit = waits_with_a_limit(name) && !off(view, node);
    let awaited = view
        .parent(node)
        .is_some_and(|outer| view.kind(outer) == "await_expression");
    match receiver(view, node) {
        Some(on) if limit && !awaited => vec![(on, Reach::Chain)],
        _ if limit || RACES.contains(&name) && timed(&node) => vec![(node, Reach::Under)],
        _ => Vec::new(),
    }
}
