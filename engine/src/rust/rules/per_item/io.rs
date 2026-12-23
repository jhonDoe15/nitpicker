use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::graph::{Facts, Graph, Site, called, callers_of_marked, holder};
use crate::rust::rules::per_item::queries::{Kind, kind};
use crate::rust::rules::per_item::{chain, per_item, production};
use crate::rust::rules::support::{View, callee};

pub const ID: &str = "no-io-in-loop";
const BOUNDED: &[&str] = &["buffer_unordered", "buffered", "join_all", "try_join_all", "for_each_concurrent"];
const QUERY: &str = "one round trip per item: read or write all items with one statement (`= any($1)`, `IN (..)`, \
                     a multi-row insert) and work in memory.";
const REQUEST: &str = "one request per item: use a batch endpoint, or send them with bounded concurrency \
                       (`buffer_unordered(n)`).";
const ANY: &str = "one query or request per item: fetch or write them together before or after the loop.";

#[derive(Default)]
pub struct IoInLoop(Graph);

fn allowed_concurrency(view: &View, node: u32) -> bool {
    let mut at = view.parent(node);
    while let Some(outer) = at.filter(|outer| view.kind(*outer) != "function_item") {
        if view.kind(outer) == "call_expression" {
            let name = callee(view, outer).unwrap_or_default();
            if BOUNDED.contains(&name) {
                return true;
            }
        }
        at = view.parent(outer);
    }
    false
}

fn first_success(view: &View, around: u32, call: u32) -> bool {
    let inside = |outer: u32| {
        let (outer, call) = (&view.nodes[outer as usize], &view.nodes[call as usize]);
        outer.start <= call.start && call.end <= outer.end
    };
    let good = |pattern: &str| pattern.starts_with("Ok(") || pattern.starts_with("Some(");
    view.below(around)
        .filter(|node| matches!(view.kind(*node), "return_expression" | "break_expression"))
        .any(|exit| {
            let mut at = view.parent(exit);
            while let Some(outer) = at.filter(|outer| *outer != around) {
                let found = match view.kind(outer) {
                    "if_expression" => view.field(outer, "condition").is_some_and(|condition| {
                        view.kind(condition) == "let_condition"
                            && view.field(condition, "pattern").is_some_and(|p| good(view.text(p)))
                            && inside(condition)
                    }),
                    "match_arm" => {
                        view.field(outer, "pattern").is_some_and(|p| good(view.text(p)))
                            && view.parent(outer).and_then(|block| view.parent(block)).is_some_and(|matched| {
                                view.field(matched, "value").is_some_and(inside)
                            })
                    }
                    _ => false,
                };
                if found {
                    return true;
                }
                at = view.parent(outer);
            }
            false
        })
}

fn memoised(view: &View, function: u32, query: u32) -> bool {
    let start = view.nodes[query as usize].start;
    let early = view
        .below(function)
        .any(|node| view.kind(node) == "return_expression" && view.nodes[node as usize].end < start);
    let text = view.text(function).to_ascii_lowercase();
    early && (text.contains("cache") || text.contains("memo"))
        || text.contains("get_or_init")
        || text.contains("get_with")
}

fn looped(view: &View, call: u32, found: Option<Kind>) -> Option<u32> {
    let around = per_item(view, call)?;
    let request = found == Some(Kind::Request);
    let bounded = request && allowed_concurrency(view, call);
    let skipped = bounded || first_success(view, around, call);
    (!skipped).then_some(around)
}

impl crate::engine::FileRule for IoInLoop {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let mut facts = Facts::default();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if !production(&view, call) {
                continue;
            }
            let found = kind(&view, call);
            if let Some(found) = found {
                let function = holder(&view, call);
                let owner = crate::rust::rules::support::outer_function(&view, call);
                if let Some((function, owner)) = function.zip(owner)
                    && !memoised(&view, owner, call)
                {
                    facts.marked.push((function, Site::of(&view, call)));
                }
                if looped(&view, call, Some(found)).is_some() {
                    let advice = if found == Kind::Query { QUERY } else { REQUEST };
                    let site = Site::of(&view, call);
                    let last = chain(&view, call).first().and_then(|top| callee(&view, *top)).unwrap_or_default();
                    out.push(finding(&file.path, &site, format!("`{last}` runs on every pass of the loop, {advice}")));
                }
                continue;
            }
            let Some(target) = called(&view, call) else { continue };
            if let Some(function) = holder(&view, call) {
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
