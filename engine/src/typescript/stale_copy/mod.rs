//! `stale-prop-copy`: a child copies a prop into `useState`, and its parent hands it another value while it stays
//! mounted, so the child goes on showing and saving the first one. The two components are usually in different files.
mod child;
mod parent;

use crate::typescript::ParsedFile;
use crate::typescript::row_fetches::declared_names;
use crate::typescript::row_fetches::find::{Body, Callable, Module, default_function, function_named};
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use parent::{Known, Stale};
use std::collections::{BTreeMap, BTreeSet};

const COMMAND: &str = "stale-prop-copy";
const EXTENSIONS: [&str; 2] = ["tsx", "jsx"];
const NAMED: usize = 3;

fn considered(relative: &str) -> bool {
    has_extension(relative, &EXTENSIONS) && !relative.contains(".stories.") && !relative.contains("__mocks__")
}

fn listed(copies: &[String]) -> String {
    let named: Vec<String> = copies.iter().take(NAMED).map(|name| format!("`{name}`")).collect();
    let more = if copies.len() > NAMED {
        format!(" and {} more", copies.len() - NAMED)
    } else {
        String::new()
    };
    named.join(", ") + &more
}

fn message(stale: &Stale) -> String {
    format!(
        "`{child}` keeps the first `{prop}` it gets: it copies it into its own state ({copies}) and stays mounted when \
         `{setter}` picks another one, so it goes on showing the old value. Give it a `key` that changes with \
         `{value}`, such as an id, or let it read the prop instead of a copy.",
        child = stale.child,
        prop = stale.prop,
        copies = listed(&stale.copies),
        setter = stale.setter,
        value = stale.value,
    )
}

/// Where the bodies of the file's own components start.
fn bodies(parsed: &ParsedFile) -> BTreeSet<u32> {
    let module = Module::of(parsed);
    let mut starts = BTreeSet::new();
    let mut component = |from: Module, callable: Callable| match callable.body {
        Body::Block(body) if from.path == parsed.path => drop(starts.insert(body.span.start)),
        _ => {}
    };
    for name in declared_names(parsed) {
        function_named(module, &name, &mut component);
    }
    default_function(module, &mut component);
    starts
}

/// The first finding of each place, by where it starts.
fn sites(parsed: &ParsedFile) -> BTreeMap<u32, String> {
    let module = Module::of(parsed);
    let nodes = Nodes::of(module.program);
    let (starts, mut known) = (bodies(parsed), Known::new());
    let mut found = BTreeMap::new();
    for (_, kind) in nodes.within(module.program.span) {
        if let AstKind::FunctionBody(body) = kind
            && starts.contains(&body.span.start)
        {
            for stale in parent::read(&nodes, module, body, &mut known) {
                found.entry(stale.at.start).or_insert_with(|| message(&stale));
            }
        }
    }
    found
}

pub fn check() -> Check<String> {
    Check {
        command: COMMAND,
        considered,
        concerned: |text| text.contains("useState"),
        found: |file| Some(sites(file.parsed)),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
