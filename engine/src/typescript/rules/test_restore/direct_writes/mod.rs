//! `createWriteTracker`: the writes to `process.env`, globals, storage, cookies and the working directory a test
//! file makes, minus those a hook, a `finally`, a later write or a stub puts back.
mod restore_signals;
mod state_writes;
mod write_keys;

use super::is_restored_by_hook_or_finally as is_restored;
use crate::typescript::rules::support::nodes::enclosing_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use restore_signals::{
    CLEARING_HOOKS, Placed, enclosing_function_name, in_each_hook, is_named_page_function, is_put_back_by_later_write,
    is_stubbed_away, restores_later, stubbed_name,
};
use state_writes::{
    COOKIE_KEY, STORAGE_KEYS, asserted_empty_storage, cookie_key, is_cypress_spec, runs_in_page, saved_value_key,
    state_call,
};
use std::borrow::Cow;
use std::collections::HashSet;
use write_keys::{direct_write_key, member_of, runs_per_test, target_key, write_message};

pub struct WriteTracker<'a, 'v, 's> {
    scopes: &'a Scopes<'v, 's>,
    reset_per_test: bool,
    writes: Vec<Placed<'s>>,
    body_restores: Vec<Placed<'s>>,
    restored_keys: HashSet<String>,
    hook_calls: HashSet<String>,
    clearing_calls: HashSet<String>,
    stubbed: HashSet<String>,
    clears: Vec<Placed<'s>>,
}

impl<'a, 'v, 's> WriteTracker<'a, 'v, 's> {
    pub fn new(scopes: &'a Scopes<'v, 's>) -> Self {
        WriteTracker {
            scopes,
            reset_per_test: is_cypress_spec(scopes),
            writes: Vec::new(),
            body_restores: Vec::new(),
            restored_keys: HashSet::new(),
            hook_calls: HashSet::new(),
            clearing_calls: HashSet::new(),
            stubbed: HashSet::new(),
            clears: Vec::new(),
        }
    }

    fn read_key(&self, target: Node) -> Option<String> {
        target_key(self.scopes, member_of(target)).or_else(|| cookie_key(self.scopes, target))
    }

    fn puts_back_saved_value(&self, node: Node, key: &str) -> bool {
        let Some(right) = node.node("right").filter(|_| node.is("AssignmentExpression")) else {
            return false;
        };
        saved_value_key(self.scopes, right, &|target| self.read_key(target)).as_deref() == Some(key)
    }

    fn skips_write(&self, node: Node, key: &str) -> bool {
        !runs_per_test(node)
            || runs_in_page(node)
            || is_named_page_function(self.scopes, node)
            || (self.reset_per_test && (STORAGE_KEYS.contains(&key) || key == COOKIE_KEY))
    }

    fn puts_back_later(&self, node: Node, key: &str) -> bool {
        is_put_back_by_later_write(key)
            && self
                .writes
                .iter()
                .any(|write| write.key == key && enclosing_function(write.node) == enclosing_function(node))
    }

    fn sort_write(&mut self, node: Node<'s>, key: String, clears: bool) {
        if is_restored(node) {
            self.restored_keys.insert(key);
        } else if clears || self.puts_back_saved_value(node, &key) || self.puts_back_later(node, &key) {
            self.body_restores.push(Placed { node, key });
        } else {
            self.writes.push(Placed { node, key });
        }
    }

    pub fn record(&mut self, node: Node<'s>) {
        let call = node.is("CallExpression");
        if let Some(emptied) = call.then(|| asserted_empty_storage(self.scopes, node)).flatten() {
            self.body_restores.push(Placed { node, key: emptied });
            return;
        }
        let stored = call.then(|| state_call(self.scopes, node)).flatten();
        let clears = stored.as_ref().is_some_and(|stored| !stored.writes);
        if let Some(stored) = stored.as_ref().filter(|_| clears) {
            if in_each_hook(node) {
                self.restored_keys.insert(stored.key.clone());
                return;
            }
            self.clears.push(Placed {
                node,
                key: stored.key.clone(),
            });
        }
        let key = stored
            .map(|stored| stored.key)
            .or_else(|| direct_write_key(self.scopes, node));
        if let Some(key) = key.filter(|key| !self.skips_write(node, key)) {
            self.sort_write(node, key, clears);
        }
    }

    pub fn call(&mut self, node: Node<'s>) {
        self.record(node);
        let Some(callee) = node.node("callee") else { return };
        let named = callee
            .is("Identifier")
            .then(|| callee.name().map(Cow::into_owned))
            .flatten();
        let restored = is_restored(node);
        if let Some(name) = named.as_ref().filter(|_| restored) {
            self.hook_calls.insert(name.clone());
        }
        let hook = named
            .as_ref()
            .is_some_and(|name| CLEARING_HOOKS.contains(&name.as_str()));
        if hook || in_each_hook(node) || restored {
            let arguments = node.nodes("arguments");
            for each in std::iter::once(callee)
                .chain(arguments)
                .filter(|each| each.is("Identifier"))
            {
                self.clearing_calls.extend(each.name().map(Cow::into_owned));
            }
        }
        if let Some(stub) = stubbed_name(node) {
            self.stubbed.insert(stub);
        }
    }

    /// The writes nothing restores, with the message of each.
    pub fn unrestored(&self) -> Vec<(Node<'s>, &'static str)> {
        let via_helpers = self
            .writes
            .iter()
            .filter(|write| enclosing_function_name(write.node).is_some_and(|name| self.hook_calls.contains(&name)));
        let cleared = self.clears.iter().filter(|clear| {
            self.clearing_calls
                .contains(&enclosing_function_name(clear.node).unwrap_or_default())
        });
        let mut restored: HashSet<&str> = self.restored_keys.iter().map(String::as_str).collect();
        restored.extend(via_helpers.chain(cleared).map(|each| each.key.as_str()));
        self.writes
            .iter()
            .filter(|write| {
                !(restored.contains(write.key.as_str())
                    || is_stubbed_away(&write.key, &self.stubbed)
                    || restores_later(write, &self.body_restores))
            })
            .map(|write| (write.node, write_message(&write.key)))
            .collect()
    }
}
