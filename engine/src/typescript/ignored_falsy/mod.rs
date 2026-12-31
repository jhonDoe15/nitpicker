mod destination;
mod field;
mod forms;
mod message;
mod origin;

use crate::typescript::support::each_file::{Check, has_extension};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::{EXTENSIONS, ParsedFile, SharedFile};
use field::{Fields, Lazy};
use origin::Origins;
use oxc_span::Span;
use std::cell::LazyCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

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

fn rows(parsed: &ParsedFile, nodes: &Nodes, handlers: &HashSet<PathBuf>) -> BTreeMap<u32, String> {
    let context = Context {
        nodes,
        origins: Origins::of(nodes, parsed, handlers),
        fields: LazyCell::new(Box::new(|| Fields::of(nodes, parsed))),
        stores: LazyCell::new(Box::new(|| destination::store::users(nodes))),
        emptied: LazyCell::new(Box::new(|| forms::emptied(nodes))),
        zero_refused: LazyCell::new(Box::new(|| forms::zero_refused(nodes))),
        zeros: LazyCell::new(Box::new(|| field::zeros::zeros(nodes))),
    };
    forms::all(&context)
}

/// The check of one project: which of its functions take uploaded files is read before its files are checked.
pub fn check(args: &[String]) -> Check<String, impl Fn(&SharedFile) -> Option<BTreeMap<u32, String>> + Sync + use<>> {
    let handlers = origin::uploads::scan(args);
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
        found: move |file: &SharedFile| Some(rows(file, file.nodes(), &handlers)),
        messages: std::marker::PhantomData,
    }
}
