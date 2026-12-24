use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::batch::around::branch::one_of_several_actions;
use crate::rust::rules::per_item::batch::around::order::{
    feeds_the_next_pass, read_table, takes_locks, written_tables,
};
use crate::rust::rules::per_item::batch::around::place::{embedded, other_work, passed_on};
use crate::rust::rules::per_item::batch::around::worth_it;
use crate::rust::rules::per_item::batch::helper::{Helper, batchable, helper, varying_arguments};
use crate::rust::rules::per_item::graph::{Facts, Holders, Site, called};
use crate::rust::rules::per_item::queries::{Library, library};
use crate::rust::rules::per_item::shape::deferred::{Memo, deferred, skipped_file};
use crate::rust::rules::per_item::shape::exits::runs_once;
use crate::rust::rules::per_item::shape::recorded::{own_transaction, records_a_send};
use crate::rust::rules::per_item::shape::{chain, loop_bound, per_item};
use crate::rust::rules::support::{View, arguments, callee, in_test, outer_function};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

pub const ID: &str = "no-io-in-loop";
const TARGETS: &[&str] = &["pool", "conn", "db", "shard", "tenant"];

struct Repeated {
    target: String,
    site: Site,
    varying: Vec<usize>,
    passed_on: bool,
    ordered: bool,
    beside: Vec<Option<String>>,
    writes: Vec<String>,
}

struct Direct {
    site: Site,
    message: String,
    beside: Vec<Option<String>>,
    reads: Option<String>,
}

impl Repeated {
    fn runs_per_item(&self, helper: &Helper) -> bool {
        let kept = self.passed_on || helper.statement == Statement::Lookup;
        let rereads = helper.reads.as_ref().is_some_and(|table| self.writes.contains(table));
        kept && !rereads && !self.ordered && helper.keys.iter().any(|key| self.varying.contains(key))
    }

    fn message(&self, helper: &Helper) -> String {
        let (name, inner) = (&self.site.text, &helper.site.text);
        format!("`{name}` is called on every pass of the loop and runs `{inner}`, {}", helper.statement.advice())
    }
}

#[derive(Default)]
struct Found {
    declared: Vec<String>,
    helpers: Vec<(String, Helper)>,
    querying: Vec<(String, Vec<String>)>,
    direct: Vec<Direct>,
    repeated: Vec<Repeated>,
}

#[derive(Default)]
struct Names {
    holders: Holders,
    memo: Memo,
}

#[derive(Default)]
pub struct IoInLoop(Mutex<BTreeMap<String, Found>>);

fn per_target(view: &View, around: u32, call: u32) -> bool {
    arguments(view, call).iter().any(|argument| {
        chain(view, *argument).last().is_some_and(|base| {
            let text = view.text(*base).trim_start_matches(['&', '*']).trim_start_matches("mut ");
            loop_bound(view, around, text) && TARGETS.iter().any(|target| text.contains(target))
        })
    })
}

fn looped(view: &View, call: u32, direct: bool) -> Option<u32> {
    let around = per_item(view, call)?;
    let left =
        per_target(view, around, call) || records_a_send(view, around, call, direct) || runs_once(view, around, call);
    (!left).then_some(around)
}

fn named_helper(view: &View, call: u32, library: Library, names: &mut Names) -> Option<(String, Helper)> {
    if deferred(view, call) || names.memo.covers(view, call) || own_transaction(view, call) {
        return None;
    }
    Some((names.holders.of(view, call)?, helper(view, call, library)?))
}

fn only_queries(view: &View, call: u32, names: &mut Names) -> Option<(String, Vec<String>)> {
    let function = outer_function(view, call)?;
    if takes_locks(view, function) || !other_work(view, function, call).is_empty() {
        return None;
    }
    Some((names.holders.of(view, call)?, written_tables(view, function)))
}

fn direct(view: &View, call: u32, library: Library) -> Option<Direct> {
    let around = looped(view, call, true)?;
    let statement = batchable(view, around, call, library)?;
    let last = callee(view, call).unwrap_or_default();
    let message = format!("`{last}` runs on every pass of the loop, {}", statement.advice());
    Some(Direct {
        site: Site::of(view, call),
        message,
        beside: other_work(view, around, call),
        reads: read_table(view, call),
    })
}

fn repeated(view: &View, call: u32) -> Option<Repeated> {
    let around = looped(view, call, false).filter(|around| worth_it(view, *around, call))?;
    let given = arguments(view, call).into_iter().flat_map(|argument| view.below(argument));
    let given: Vec<u32> = given.filter(|inner| view.kind(*inner) == "identifier").collect();
    if feeds_the_next_pass(view, around, &given) {
        return None;
    }
    Some(Repeated {
        target: called(view, call)?,
        site: Site::of(view, call),
        varying: varying_arguments(view, around, call),
        passed_on: passed_on(view, call),
        ordered: one_of_several_actions(view, around, call, None),
        beside: other_work(view, around, call),
        writes: written_tables(view, around),
    })
}

impl crate::engine::FileRule for IoInLoop {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let view = View::of(file);
        if skipped_file(file) || embedded(&view) {
            return;
        }
        let mut facts = Facts::default();
        facts.declare(&view);
        let mut found = Found { declared: facts.declared, ..Found::default() };
        let mut names = Names::default();
        let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
        for call in calls.filter(|call| !in_test(&view, *call)) {
            let Some(library) = library(&view, call) else {
                found.repeated.extend(repeated(&view, call));
                continue;
            };
            found.querying.extend(only_queries(&view, call, &mut names));
            found.helpers.extend(named_helper(&view, call, library, &mut names));
            found.direct.extend(direct(&view, call, library));
        }
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default();
        let (mut seen, mut twice) = (HashSet::new(), HashSet::new());
        for name in files.values().flat_map(|found| &found.declared) {
            if !seen.insert(name) {
                twice.insert(name);
            }
        }
        let helpers: HashMap<&String, &Helper> =
            files.values().flat_map(|found| &found.helpers).map(|(name, helper)| (name, helper)).collect();
        let querying: HashMap<&String, &Vec<String>> =
            files.values().flat_map(|found| &found.querying).map(|(name, writes)| (name, writes)).collect();
        let alone = |beside: &[Option<String>], reads: &Option<String>| {
            beside.iter().all(|other| {
                let known = other.as_ref().filter(|name| !twice.contains(name));
                let writes = known.and_then(|name| querying.get(name));
                writes.is_some_and(|writes| !reads.as_ref().is_some_and(|table| writes.contains(table)))
            })
        };
        for (file, found) in &files {
            for query in found.direct.iter().filter(|query| alone(&query.beside, &query.reads)) {
                out.push(finding(file, &query.site, query.message.clone()));
            }
            for call in found.repeated.iter().filter(|call| !twice.contains(&call.target)) {
                let helper = helpers.get(&call.target).filter(|helper| call.runs_per_item(helper));
                if let Some(helper) = helper.filter(|helper| alone(&call.beside, &helper.reads)) {
                    out.push(finding(file, &call.site, call.message(helper)));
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
