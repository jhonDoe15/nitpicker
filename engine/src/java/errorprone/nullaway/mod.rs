//! NullAway's dereference check on the engine's own control-flow graph: which expressions may be null where
//! they are dereferenced. Follows NullAway 0.14.2 (MIT licence, Copyright (c) 2017 Uber Technologies, Inc.):
//! facts are kept per access path (a local, a field chain, a call without arguments), joined where paths meet.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
mod contracts;
mod fields;
mod flow;
mod functional;
pub(super) mod locations;
mod locations_fix;
mod lookup;
mod map_fills;
pub(super) mod marking;
mod models;
mod partitions;
mod sites;
mod streams;
mod unit;
use crate::java::flow::cfg::{Cfg, unwrap};
use flow::store::{Store, join, read};
pub(super) use lookup::whole_array;
use lookup::{boolean_constant, has_model, map_method, modelled, nullable_model, promises_value};
use std::collections::HashMap;
use tree_sitter::Node;
pub use unit::null_away;

const ABSENT: u8 = 0;
const NULL: u8 = 1;
const NONNULL: u8 = 2;
const NULLABLE: u8 = 3;
const BOTTOM: u8 = 4;

/// What was already reported: a node and the kind of finding, since one node can carry two kinds.
type Seen = std::collections::HashSet<(usize, u8)>;
const DEREFERENCED: u8 = 0;
const PASSED: u8 = 1;
const RETURNED: u8 = 2;
const STORED: u8 = 3;
const UNBOXED: u8 = 4;
const SELECTED: u8 = 5;
const LOOPED: u8 = 6;

fn annotated_packages<'a>(context: &'a Context) -> &'a [String] {
    &context.nullaway_packages
}

fn annotated(context: &Context, class: &str) -> bool {
    let packages = annotated_packages(context);
    let listed = packages.is_empty()
        || packages
            .iter()
            .any(|package| class.starts_with(package.as_str()) && class[package.len()..].starts_with('.'));
    context.resolver.index.null_checked(class, listed)
}

fn strip(mut node: Node) -> Node {
    loop {
        let inner = unwrap(node);
        match inner.tag() {
            "cast_expression" => match inner.child_by_field_name("value") {
                Some(value) => node = value,
                None => return inner,
            },
            _ => return inner,
        }
    }
}

struct Flow<'a, 't> {
    context: &'a Context<'a>,
    cfg: Cfg<'t>,
    paths: HashMap<String, usize>,
    values: HashMap<(usize, usize), u8>,
    /// Which lowering of a `finally` body is being worked on.
    copy: usize,
    /// Names bound inside the body: parameters, declared variables, loop and catch variables.
    locals: std::collections::HashSet<String>,
    /// What is known where a lambda or a class inside a method starts, by node.
    inner: HashMap<usize, Vec<(String, u8)>>,
    /// The switch expression each result node belongs to.
    owners: HashMap<usize, usize>,
}

/// Whether a debug switch (`resolver` for call resolution, `steps` for step values) names the line of a node,
/// as a list of `File.java:line` path endings.
fn traced(context: &Context, node: Node, switch: &'static str) -> bool {
    static WANTED: std::sync::OnceLock<HashMap<&'static str, Vec<String>>> = std::sync::OnceLock::new();
    let wanted = WANTED.get_or_init(|| {
        let listed = |switch: &'static str| {
            (
                switch,
                crate::engine::settings::debug_value(switch).map_or_default(|list| {
                    list.split(',')
                        .filter(|one| !one.is_empty())
                        .map(String::from)
                        .collect()
                }),
            )
        };
        HashMap::from([listed("resolver"), listed("steps")])
    });
    let lines = &wanted[switch];
    !lines.is_empty() && {
        let place = format!("{}:{}", context.file.path, node.start_position().row + 1);
        lines.iter().any(|one| place.ends_with(one.as_str()))
    }
}
