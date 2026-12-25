use super::site::Fate;
use super::{Call, Function, Site, looping};
use crate::rust::rules::support::{View, callee};
use std::collections::{HashMap, HashSet};

const RARE: &[&str] = &[
    "main",
    "new",
    "default",
    "init",
    "setup",
    "start",
    "startup",
    "boot",
    "bootstrap",
    "connect",
    "build",
    "configure",
    "login",
    "signin",
    "auth",
    "authenticate",
    "authorize",
    "oauth",
    "register",
    "download",
    "install",
    "upgrade",
];

const ENDS: &[&str] = &["shutdown", "teardown"];

pub(super) struct MethodCall {
    pub name: String,
    pub repeats: bool,
    pub from: Function,
}

pub fn method_name(view: &View, call: u32) -> Option<String> {
    let function = view.field(call, "function")?;
    let kind = view.kind(function);
    let method = matches!(kind, "field_expression" | "scoped_identifier");
    callee(view, call).filter(|_| method).map(str::to_string)
}

pub fn runs_rarely(caller: &str) -> bool {
    let spoken = caller.replace("log_in", "login").replace("sign_in", "signin");
    spoken.split('_').any(|word| RARE.contains(&word))
}

pub(super) struct Project<'p> {
    pub handlers: HashSet<&'p String>,
    pub calls: HashMap<&'p String, Vec<&'p Call>>,
    pub methods: HashMap<&'p str, Vec<&'p MethodCall>>,
    pub shared_names: HashSet<String>,
    pub commands: HashSet<&'p String>,
}

impl Project<'_> {
    fn handles(&self, function: &Function) -> bool {
        function.keys.iter().any(|key| self.handlers.contains(key))
    }

    fn caller(&self, site: &Site) -> Option<String> {
        let calls = site.within.keys.iter().flat_map(|key| self.calls.get(key)).flatten();
        let calls = calls.filter(|call| !(call.followed && site.within.gives_up_self));
        let mut reasons = calls
            .filter(|call| site.fate == Fate::Used || call.used)
            .filter_map(|call| {
                let by = match call.repeat {
                    Some(_) => Some("a loop".to_string()),
                    None if self.handles(&call.from) => Some(format!("the handler `{}`", call.from.name)),
                    None => {
                        let serves = call.from.method && !runs_rarely(&call.from.name);
                        serves.then(|| format!("the method `{}`", call.from.name))
                    }
                };
                by.map(|by| format!("on every call of `{}`, which {by} calls", site.within.name))
            });
        reasons.next()
    }

    fn method(&self, site: &Site) -> Option<String> {
        if site.built_once_for_its_loop {
            return None;
        }
        let name = site.within.name.as_str();
        let seen = self.methods.get(name).filter(|_| !self.shared_names.contains(name));
        let seen = seen.map(Vec::as_slice).unwrap_or_default();
        let repeating = seen.iter().find_map(|call| {
            let handler = || {
                self.handles(&call.from)
                    .then(|| format!("the handler `{}`", call.from.name))
            };
            if call.repeats {
                Some("a loop".to_string())
            } else {
                handler()
            }
        });
        if repeating.is_none() && !seen.is_empty() && seen.iter().all(|call| runs_rarely(&call.from.name)) {
            return None;
        }
        let other = || seen.iter().find(|call| !runs_rarely(&call.from.name));
        let by = repeating.or_else(|| other().map(|call| format!("`{}`", call.from.name)));
        let by = by.map_or_else(String::new, |by| format!(", which {by} calls"));
        Some(format!("on every call of the method `{name}`{by}"))
    }

    pub fn reason(&self, site: &Site) -> Option<String> {
        if site.fate == Fate::Kept {
            return None;
        }
        if let Some(repeat) = site.repeat {
            return (site.fate == Fate::Used).then(|| looping(repeat).to_string());
        }
        if site.within.name.split('_').any(|word| ENDS.contains(&word)) || self.commands.contains(&site.within.holder) {
            return None;
        }
        if site.in_a_route {
            return Some("on every request to the route's handler".to_string());
        }
        if site.fate == Fate::Used {
            if self.handles(&site.within) {
                return Some(format!("on every request to the handler `{}`", site.within.name));
            }
            if site.within.method {
                return self.method(site);
            }
        }
        self.caller(site)
            .filter(|_| site.within.plain || site.fate == Fate::Returned)
    }
}
