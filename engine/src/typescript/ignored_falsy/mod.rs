mod destination;
mod field;
mod forms;
mod message;
mod origin;

use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::{EXTENSIONS, ParsedFile};
use field::{Fields, Lazy};
use origin::Origins;
use oxc_span::Span;
use std::cell::LazyCell;
use std::collections::{BTreeMap, HashSet};

const COMMAND: &str = "ignored-falsy-value";

type Deferred<'n, T> = LazyCell<T, Box<dyn FnOnce() -> T + 'n>>;

pub struct Context<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub origins: Origins<'n, 'b>,
    pub fields: Lazy<'n>,
    pub stores: Deferred<'n, Vec<Span>>,
    pub emptied: Deferred<'n, Vec<(Span, &'b str)>>,
    pub zero_refused: Deferred<'n, Vec<(Span, &'b str)>>,
    pub zeros: Deferred<'n, HashSet<&'b str>>,
}

impl Context<'_, '_> {
    pub fn is_stored_from(&self, at: u32) -> bool {
        self.stores.iter().any(|span| span.start <= at && at < span.end)
    }
}

fn rows(parsed: &ParsedFile, nodes: &Nodes) -> BTreeMap<u32, String> {
    let context = Context {
        nodes,
        origins: Origins::of(nodes, parsed),
        fields: LazyCell::new(Box::new(|| Fields::of(nodes, parsed))),
        stores: LazyCell::new(Box::new(|| destination::store::users(nodes))),
        emptied: LazyCell::new(Box::new(|| forms::emptied(nodes))),
        zero_refused: LazyCell::new(Box::new(|| forms::zero_refused(nodes))),
        zeros: LazyCell::new(Box::new(|| field::zeros::zeros(nodes))),
    };
    forms::all(&context)
}

pub fn check() -> Check<String> {
    let considered = |relative: &str| has_extension(relative, EXTENSIONS);
    let concerned = |text: &str| {
        ["||", "&&", "if", "?", "pickBy", "filter("]
            .iter()
            .any(|sign| text.contains(sign))
    };
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| Some(rows(file.parsed, file.nodes())),
    }
}

/// Reads which functions of the project take uploaded files, before its files are checked.
pub fn prepare(args: &[String]) {
    origin::uploads::scan(args);
}

pub fn run(args: &[String]) {
    prepare(args);
    each_file(args, &check());
}
