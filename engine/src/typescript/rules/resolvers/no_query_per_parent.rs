//! `no-query-per-parent`: a GraphQL field resolver whose parent type is returned as a list runs a database
//! query or a remote call of its own, so N parents cost N queries. Calls through a DataLoader or a cache, Prisma's
//! batched `findUnique`, and calls in a loop (another rule's finding) are left alone.
use super::sites::{Bindings, Site, resolver_site};
use crate::typescript::rules::Context;
use crate::typescript::rules::collections::loops::enclosing_loop;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::effects::callees::written::effects_of;
use crate::typescript::rules::effects::describe_path;
use crate::typescript::rules::effects::summaries::State;
use crate::typescript::rules::effects::tags::{get, has};
use crate::typescript::rules::held_scopes::estree_calls::calls_within;
use crate::typescript::rules::loop_repeats::chains::outer_calls;
use crate::typescript::rules::support::nodes::chained_call;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::imports::imported_bindings;
use regex::Regex;
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::LazyLock;

const RULE: &str = "no-query-per-parent";
const MESSAGE: &str = "This field resolver runs {{callee}} once per `{{parent}}` object, and `{{parent}}` is returned as a list: N parents cost N queries. Batch it with a DataLoader created per request (`loaders.owner.load(parent.ownerId)`), read data already on the parent, or read a request-scoped cache. An exception fits only when the list of `{{parent}}` objects is always tiny.";
const KINDS: [&str; 3] = ["database", "remote", "message"];
const LOADER_METHODS: [&str; 2] = ["load", "loadMany"];
const PRISMA_BATCHED: [&str; 2] = ["findUnique", "findUniqueOrThrow"];

static LOADER_WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)loader|cache").expect("pattern"));
static PRISMA_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)prisma").expect("pattern"));

struct IoEffect {
    kind: &'static str,
    path: Vec<String>,
}

struct Check<'c, 'a, 'v> {
    program: Node<'v>,
    scopes: &'c Scopes<'a, 'v>,
    types: &'c RefCell<Types>,
    bindings: Bindings,
    state: State,
    found: Vec<(Node<'v>, String)>,
}

/// `namesOf`: the method, then the names of what it is called on, innermost last; a computed member or
/// another expression counts as an empty name.
fn names_of(call: Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut pending = if call.is("CallExpression") {
        call.node("callee")
    } else {
        call.node("tag")
    };
    while let Some(current) = pending {
        match current.kind() {
            "MemberExpression" => {
                let name = if current.flag("computed") {
                    None
                } else {
                    current.node("property").and_then(|property| property.name())
                };
                names.push(name.map_or_default(Cow::into_owned));
                pending = current.node("object");
            }
            "CallExpression" => pending = current.node("callee"),
            _ => {
                names.push(
                    current
                        .name()
                        .filter(|_| current.is("Identifier"))
                        .map_or_default(Cow::into_owned),
                );
                pending = None;
            }
        }
    }
    names
}

fn is_batched(call: Node) -> bool {
    let names = names_of(call);
    let method = names.first().map_or_default(String::as_str);
    LOADER_METHODS.contains(&method) || names.iter().skip(1).any(|name| LOADER_WORDS.is_match(name))
}

impl<'v> Check<'_, '_, 'v> {
    /// `ioEffect`; `None` when the compiler refused.
    fn io_effect(&mut self, call: Node<'v>) -> Option<Option<IoEffect>> {
        let mut types = self.types.borrow_mut();
        let effects = effects_of(&mut types, &mut self.state, self.scopes, call)?;
        let Some(kind) = KINDS.into_iter().find(|kind| has(&effects, kind)) else {
            return Some(None);
        };
        Some(get(&effects, kind).cloned().map(|path| IoEffect { kind, path }))
    }

    fn is_prisma_batched(&self, call: Node) -> bool {
        let names = names_of(call);
        let prisma = names.iter().any(|name| PRISMA_NAME.is_match(name))
            || self
                .bindings
                .values()
                .any(|binding| binding.module.ends_with("prisma/client"));
        prisma && names.iter().any(|name| PRISMA_BATCHED.contains(&name.as_str()))
    }

    fn reported(&mut self, call: Node<'v>) -> Option<Option<IoEffect>> {
        let Some(effect) = self.io_effect(call)? else {
            return Some(None);
        };
        if effect.kind == "message"
            || is_batched(call)
            || self.is_prisma_batched(call)
            || enclosing_loop(call, self.types)?.is_some()
        {
            return Some(None);
        }
        let direct = chained_call(call);
        for outer in outer_calls(call)
            .into_iter()
            .filter(|outer| direct == Some(*outer) || !is_batched(*outer))
        {
            if self.io_effect(outer)?.is_some_and(|outer| outer.kind == effect.kind) {
                return Some(None);
            }
        }
        Some(Some(effect))
    }

    fn check(&mut self, site: &Site<'v>) -> Option<()> {
        let listed = self
            .types
            .borrow_mut()
            .list_parents(self.program)?
            .contains(&site.parent);
        let Some(body) = site.function.node("body").filter(|_| listed) else {
            return Some(());
        };
        for call in calls_within(body) {
            if let Some(effect) = self.reported(call)? {
                self.found.push((
                    call,
                    interpolate(
                        MESSAGE,
                        &[("callee", &describe_path(&effect.path)), ("parent", &site.parent)],
                    ),
                ));
            }
        }
        Some(())
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let bindings = imported_bindings(view.program());
    let sites: Vec<Site> = view.nodes().filter_map(|node| resolver_site(&bindings, node)).collect();
    if sites.is_empty() {
        return;
    }
    let setting = context.setting(&format!("{RULE}.test-sources")).map(str::to_string);
    let mut state: State = {
        let mut borrowed = types.borrow_mut();
        if borrowed.refused.is_some() {
            return;
        }
        borrowed.take_store()
    };
    state.with_tests(setting.as_deref());
    let mut check = Check {
        program: view.program(),
        scopes,
        types,
        bindings,
        state,
        found: Vec::new(),
    };
    for site in &sites {
        if check.check(site).is_none() {
            types
                .borrow_mut()
                .refuse("a question of the per-parent query check had no answer");
        }
        if types.borrow().refused.is_some() {
            break;
        }
    }
    let refused = types.borrow().refused.is_some();
    let Check { state, found, .. } = check;
    types
        .borrow_mut()
        .put_store(if refused { state.after_refusal() } else { state });
    if refused {
        return;
    }
    for (call, text) in found {
        context.report_range(RULE, call.start(), Some(call.end()), text);
    }
}
