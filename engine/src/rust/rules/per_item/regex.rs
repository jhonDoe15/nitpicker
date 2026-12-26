use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::{Facts, Graph, Holders, Site, called, called_from_loops};
use crate::rust::rules::per_item::io::finding;
use crate::rust::rules::per_item::shape::deferred::{Memo, deferred, once, skipped_file};
use crate::rust::rules::per_item::shape::{Repeat, per_element, repeated};
use crate::rust::rules::support::{View, arguments, in_test, outer_function};

pub const ID: &str = "no-regex-compiled-per-call";
const COMPILES: &[&str] = &[
    "regex::Regex::new",
    "regex::bytes::Regex::new",
    "regex::RegexSet::new",
    "regex::bytes::RegexSet::new",
    "scraper::Selector::parse",
    "scraper::selector::Selector::parse",
];
const COMPILERS: &[&str] = &["regex", "scraper"];
const SETUP: &[&str] = &["main", "new", "default", "build", "init", "setup", "from_config"];

const ONCE: &str = "compile it once in a `static` `LazyLock`.";

#[derive(Default)]
pub struct RegexPerCall(Graph);

fn literal(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "string_literal" | "raw_string_literal" => true,
        "reference_expression" | "array_expression" => view.children(node).iter().all(|inner| literal(view, *inner)),
        _ => false,
    }
}

fn keeps(view: &View, function: u32) -> bool {
    let name = view.field(function, "name").map_or("", |name| view.text(name));
    let setup = SETUP.contains(&name) || name.starts_with("init_");
    let returns = view
        .field(function, "return_type")
        .map_or("", |written| view.text(written));
    setup || ["Regex", "Selector", "Self"].iter().any(|kept| returns.contains(kept))
}

fn passed_by_name(view: &View, call: u32, facts: &mut Facts) {
    for passed in arguments(view, call) {
        if !matches!(view.kind(passed), "identifier" | "scoped_identifier") || !per_element(view, call, passed) {
            continue;
        }
        if let Some(target) = resolved(view, passed) {
            facts.in_loops.push((target, Site::of(view, passed)));
        }
    }
}

struct Reader<'v, 'f> {
    view: &'v View<'f>,
    facts: Facts,
    holders: Holders,
    memo: Memo,
}

impl Reader<'_, '_> {
    /// Notes a call that compiles a constant pattern, or reports it when it runs on every item.
    fn compiles(&mut self, call: u32) -> Option<Finding> {
        let view = self.view;
        let first = arguments(view, call).first().copied();
        let constant = first.is_some_and(|first| literal(view, first));
        let kept = outer_function(view, call).is_none_or(|function| keeps(view, function));
        if !constant || kept || once(view, call) || self.memo.covers(view, call) {
            return None;
        }
        match repeated(view, call) {
            Some(Repeat::Closure) => {
                let site = Site::of(view, call);
                let message = format!("`{}` compiles a constant pattern on every item, {ONCE}", site.text);
                return Some(Finding {
                    rule: ID.to_string(),
                    ..finding(&view.file.path, &site, message)
                });
            }
            Some(Repeat::Loop) => {}
            None => {
                let function = self.holders.of(view, call);
                let marked = function.map(|function| (function, Site::of(view, call)));
                self.facts.marked.extend(marked);
            }
        }
        None
    }

    fn calls(&mut self, call: u32, target: String) {
        let view = self.view;
        if deferred(view, call) {
            return;
        }
        let function = self.holders.of(view, call).filter(|_| !self.memo.covers(view, call));
        if let Some(function) = function {
            self.facts.calls.push((function, target.clone()));
        }
        if repeated(view, call).is_some() {
            self.facts.in_loops.push((target, Site::called(view, call)));
        }
    }
}

impl crate::engine::FileRule for RegexPerCall {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if skipped_file(file) {
            return;
        }
        let view = View::of(file);
        let mut reader = Reader {
            view: &view,
            facts: Facts::default(),
            holders: Holders::default(),
            memo: Memo::default(),
        };
        reader.facts.declare(&view);
        reader.facts.methods = methods::Facts::of(file);
        let compiles = COMPILERS.iter().any(|name| model_of(file).dependency(name).is_some());
        let called = if compiles { methods::called } else { called };
        let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
        for call in calls.filter(|call| !in_test(&view, *call)) {
            passed_by_name(&view, call, &mut reader.facts);
            match called(&view, call) {
                Some(target) if COMPILES.contains(&target.as_str()) => out.extend(reader.compiles(call)),
                Some(target) => reader.calls(call, target),
                None => {}
            }
        }
        self.0.add(&file.path, reader.facts);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.take();
        let looped = called_from_loops(&files);
        for (file, facts) in &files {
            for (function, site) in &facts.marked {
                let Some((from, call)) = looped.get(function) else {
                    continue;
                };
                let from = std::path::Path::new(from).file_name();
                let name = from.map_or_else(Default::default, |name| name.to_string_lossy());
                let message = format!(
                    "`{}` compiles a constant pattern on every call, and `{}` calls it in a loop ({name}:{}): {ONCE}",
                    site.text, call.text, call.line
                );
                out.push(Finding {
                    rule: ID.to_string(),
                    ..finding(file, site, message)
                });
            }
        }
    }
}
