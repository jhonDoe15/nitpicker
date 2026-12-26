use super::Called;
use crate::rust::rules::support::{View, arguments, callee};
use crate::wording::verbs::Act;
use crate::wording::{has_word, words};

const COPIES: &[&str] = &[
    "cache",
    "caches",
    "cached",
    "redis",
    "memo",
    "memcached",
    "kv",
    "reusable",
    "reuse",
];
const FILES: &[&str] = &[
    "fs",
    "file",
    "files",
    "dir",
    "directory",
    "path",
    "stdin",
    "stdout",
    "stderr",
    "env",
    "folder",
    "disk",
];
const BODIES: &[&str] = &[
    "request",
    "req",
    "response",
    "resp",
    "res",
    "headers",
    "params",
    "multipart",
    "body",
];
const HELD: &[&str] = &[
    "lock", "read", "write", "borrow", "try_lock", "next", "recv", "changed", "ready", "readable",
];
const CHANNELS: &[&str] = &[
    "tx", "sender", "channel", "chan", "socket", "ws", "sink", "stream", "writer", "events", "bus", "stdin",
];
const CLOSING: &[&str] = &[
    "close",
    "stop",
    "terminate",
    "kill",
    "destroy",
    "complete",
    "finish",
    "cancel",
];
const HANDLES: &[&str] = &[
    "agent",
    "browser",
    "child",
    "client",
    "conn",
    "connection",
    "consumer",
    "context",
    "cursor",
    "db",
    "driver",
    "guard",
    "handle",
    "listener",
    "pool",
    "process",
    "producer",
    "progress",
    "proxy",
    "reader",
    "recorder",
    "scheduler",
    "socket",
    "span",
    "spinner",
    "stream",
    "task",
    "timer",
    "token",
    "tunnel",
    "watcher",
    "worker",
    "writer",
    "ws",
];
const OUTDATED: &[&str] = &[
    "expired",
    "stale",
    "orphan",
    "orphans",
    "orphaned",
    "unused",
    "outdated",
    "obsolete",
    "expires",
    "expiry",
    "old",
    "older",
    "oldest",
    "sweep",
    "prune",
    "cleanup",
    "gc",
    "leftover",
    "leftovers",
    "dangling",
];
const SCHEMA: &[&str] = &[
    "schema",
    "version",
    "versions",
    "migration",
    "migrations",
    "pragma",
    "meta",
];

pub fn is_outdated(text: &str) -> bool {
    has_word(text, OUTDATED) || text.to_ascii_lowercase().contains("clean_up")
}

fn last_word(text: &str) -> String {
    words(text).pop().unwrap_or_default()
}

fn is_one_of(word: &str, known: &[&str]) -> bool {
    known.contains(&word) || word.strip_suffix('s').is_some_and(|one| known.contains(&one))
}

impl Called {
    pub fn is_cache(&self) -> bool {
        let is_constant = self.on.chars().all(|letter| !letter.is_ascii_lowercase());
        let on = if is_constant {
            self.on.to_ascii_lowercase()
        } else {
            self.on.clone()
        };
        let is_given = |given: &String| {
            let last = given.rsplit(['.', ':']).next().unwrap_or(given);
            !given.contains(['"', '(', '{']) && has_word(last, COPIES)
        };
        has_word(&on, COPIES) || has_word(&self.name, COPIES) || self.given.iter().any(is_given)
    }

    pub fn is_about_a_schema(&self) -> bool {
        let table = self.table.as_deref().unwrap_or(&self.name);
        has_word(table, SCHEMA) || table.starts_with("pg_") || table.starts_with("sqlite_")
    }

    pub fn reads_a_store(&self, view: &View) -> bool {
        if self.act != Some(Act::Read) || self.is_cache() {
            return false;
        }
        if self.is_query() {
            return !self.is_about_a_schema();
        }
        let given = arguments(view, self.call);
        let is_held = HELD.contains(&self.name.as_str()) && given.is_empty();
        let is_body = has_word(&last_word(&self.on), BODIES) && !self.on.contains('(');
        let makes = self.name.contains("_or_") || self.name.ends_with("_with");
        let on_files = has_word(&self.name, FILES) || is_one_of(&last_word(&self.on), FILES);
        !(is_held || is_body || makes || on_files || self.is_about_a_schema())
    }

    pub fn closes_down(&self) -> bool {
        let is_held = is_one_of(&last_word(&self.on), HANDLES) || is_one_of(&last_word(&self.name), HANDLES);
        CLOSING.contains(&self.first_word().as_str()) && self.given.is_empty() && is_held
    }

    pub fn changes_a_store(&self) -> bool {
        let is_change = self.act.is_some_and(Act::is_change);
        let is_channel = self.name == "send" && is_one_of(&last_word(&self.on), CHANNELS);
        let is_answer = is_one_of(&last_word(&self.on), BODIES);
        let is_text = matches!(self.name.as_str(), "write" | "write_all" | "write_str" | "add_assign");
        is_change && !self.is_cache() && !is_channel && !is_answer && !is_text && !self.closes_down()
    }

    pub fn is_primary_key_lookup(&self, view: &View) -> bool {
        view.below(self.call).any(|node| {
            view.kind(node) == "call_expression"
                && match callee(view, node) {
                    Some("find_by_id") => self.is_query(),
                    Some("find") => self.is_query() && !arguments(view, node).is_empty(),
                    _ => false,
                }
        })
    }
}
