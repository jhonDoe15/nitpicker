use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::graph::{Facts, Graph, Holders, Site, called, callers_of_marked};
use crate::rust::rules::per_item::queries::{Kind, kind};
use crate::rust::rules::per_item::shape::deferred::{deferred, Memo, skipped_file};
use crate::rust::rules::per_item::shape::exits::runs_once;
use crate::rust::rules::per_item::shape::recorded::{own_transaction, records_a_send};
use crate::rust::rules::per_item::shape::{chain, loop_bound, per_item};
use crate::rust::rules::support::{View, in_test, arguments, callee, outer_function};

pub const ID: &str = "no-io-in-loop";
const CONCURRENT: &[&str] = &["buffer_unordered", "buffered", "join_all", "for_each_concurrent"];
const COLLECTORS: &[&str] = &["FuturesUnordered", "FuturesOrdered", "JoinSet"];
const TARGETS: &[&str] = &["pool", "conn", "db", "shard", "tenant"];
const QUERY: &str = "one round trip per item: read or write all items with one statement (`= any($1)`, `IN (..)`, \
                     a multi-row insert) and work in memory.";
const REQUEST: &str = "one request per item: use a batch endpoint, or send them with bounded concurrency \
                       (`buffer_unordered(n)`).";
const ANY: &str = "one query or request per item: fetch or write them together before or after the loop.";

#[derive(Default)]
pub struct IoInLoop(Graph);

fn sent_together(view: &View, call: u32) -> bool {
    let Some(function) = outer_function(view, call) else { return false };
    let text = view.text(function);
    CONCURRENT.iter().chain(COLLECTORS).any(|name| text.contains(name))
}

fn per_target(view: &View, around: u32, call: u32) -> bool {
    arguments(view, call).iter().any(|argument| {
        chain(view, *argument).last().is_some_and(|base| {
            let text = view.text(*base).trim_start_matches(['&', '*']).trim_start_matches("mut ");
            loop_bound(view, around, text) && TARGETS.iter().any(|target| text.contains(target))
        })
    })
}

fn looped(view: &View, call: u32, found: Option<Kind>) -> Option<u32> {
    let around = per_item(view, call)?;
    let together = found == Some(Kind::Request) && sent_together(view, call);
    let apart = found == Some(Kind::Query) && per_target(view, around, call);
    let recorded = found != Some(Kind::Request) && records_a_send(view, around, call, found.is_some());
    (!together && !apart && !recorded && !runs_once(view, around, call)).then_some(around)
}

impl crate::engine::FileRule for IoInLoop {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let mut facts = Facts::default();
        if skipped_file(file) {
            return;
        }
        facts.declare(&view);
        let (mut holders, mut memo) = (Holders::default(), Memo::default());
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if in_test(&view, call) {
                continue;
            }
            let kept = !deferred(&view, call) && !memo.covers(&view, call);
            if let Some(found) = kind(&view, call) {
                if let Some(function) = holders.of(&view, call).filter(|_| kept && !own_transaction(&view, call)) {
                    facts.marked.push((function, Site::of(&view, call)));
                }
                if looped(&view, call, Some(found)).is_some() {
                    let advice = if found == Kind::Query { QUERY } else { REQUEST };
                    let site = Site::of(&view, call);
                    let last = callee(&view, call).unwrap_or_default();
                    out.push(finding(&file.path, &site, format!("`{last}` runs on every pass of the loop, {advice}")));
                }
                continue;
            }
            let Some(target) = called(&view, call) else { continue };
            if let Some(function) = holders.of(&view, call).filter(|_| kept) {
                facts.calls.push((function, target.clone()));
            }
            if looped(&view, call, None).is_some() {
                facts.in_loops.push((target, Site::of(&view, call)));
            }
        }
        self.0.add(&file.path, facts);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.take();
        let querying = callers_of_marked(&files);
        for (file, facts) in &files {
            for (target, site) in &facts.in_loops {
                if let Some(inner) = querying.get(target) {
                    let message = format!(
                        "`{}` is called on every pass of the loop and runs `{}`, {ANY}",
                        site.text, inner.text
                    );
                    out.push(finding(file, site, message));
                }
            }
        }
    }
}

pub fn finding(file: &str, site: &Site, message: String) -> Finding {
    Finding {
        file: file.to_string(),
        line: site.line,
        column: site.column,
        rule: ID.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}
