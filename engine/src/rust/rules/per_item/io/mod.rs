mod judge;
mod relay;
mod tree;

pub use judge::finding;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::methods::{Facts, called};
use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::batch::around::branch::{after_a_failure_that_skips, one_of_several_actions};
use crate::rust::rules::per_item::batch::around::order::{
    feeds_the_next_pass, inserted_tables, read_table, read_tables, takes_locks, written_table, written_tables,
};
use crate::rust::rules::per_item::batch::around::place::{embedded, other_work, passed_on};
use crate::rust::rules::per_item::batch::around::worth_it;
use crate::rust::rules::per_item::batch::callers::{Given, Parameter, given, walked_parameter};
use crate::rust::rules::per_item::batch::helper::{Helper, batchable, helper, varying_arguments};
use crate::rust::rules::per_item::batch::miss::{binds_new_id, keeps_new_id, new_id_given_to};
use crate::rust::rules::per_item::graph::{Holders, Site, declared};
use crate::rust::rules::per_item::queries::{Library, library};
use crate::rust::rules::per_item::shape::deferred::{Memo, deferred, skipped_file};
use crate::rust::rules::per_item::shape::exits::runs_once;
use crate::rust::rules::per_item::shape::recorded::{own_transaction, records_a_send};
use crate::rust::rules::per_item::shape::{chain, loop_bound, per_item, within};
use crate::rust::rules::support::{Origin, View, arguments, callee, calls, in_test, origin, outer_function, receiver};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

pub const ID: &str = "no-io-in-loop";
const STEPS: usize = 32;
const TARGETS: &[&str] = &["pool", "conn", "db", "shard", "tenant"];

struct Repeated {
    target: String,
    site: Site,
    varying: Vec<usize>,
    passed_on: bool,
    ordered: bool,
    after_a_failure: bool,
    beside: Vec<Option<String>>,
    writes: Vec<String>,
    keeps_new_id: bool,
    list: Option<Parameter>,
    calls: Vec<String>,
    reads: Vec<String>,
    inserts: Vec<String>,
    id_given_to: Vec<String>,
}

struct Direct {
    site: Site,
    message: String,
    beside: Vec<Option<String>>,
    reads: Option<String>,
    writes: Option<String>,
    list: Option<Parameter>,
    calls: Vec<String>,
    inserted: Option<String>,
    inserts: Vec<String>,
    id_given_to: Vec<String>,
}

#[derive(Default)]
struct Tables {
    writes: Vec<String>,
    reads: Vec<String>,
    inserts: Vec<String>,
}

impl Repeated {
    fn runs_per_item(&self, helper: &Helper) -> bool {
        let kept = helper.statement == Statement::Lookup || self.passed_on && !self.after_a_failure;
        let rereads = helper.reads.as_ref().is_some_and(|table| self.writes.contains(table));
        let looked_at = helper.writes.as_ref().is_some_and(|table| self.reads.contains(table));
        let numbered = looked_at && helper.statement == Statement::Insert;
        let unordered = self.keeps_new_id && helper.statement == Statement::Insert;
        kept && !rereads
            && !numbered
            && !unordered
            && !self.ordered
            && helper.keys.iter().any(|key| self.varying.contains(key))
    }

    fn message(&self, helper: &Helper) -> String {
        let (name, inner) = (&self.site.text, &helper.site.text);
        format!(
            "`{name}` is called on every pass of the loop and runs `{inner}`, {}",
            helper.statement.advice(helper.library)
        )
    }
}

#[derive(Default)]
struct Found {
    declared: Vec<String>,
    facts: Arc<Facts>,
    relays: Vec<(String, relay::Relay)>,
    helpers: Vec<(String, Helper)>,
    querying: Vec<(String, Tables)>,
    given: Vec<Given>,
    direct: Vec<Direct>,
    repeated: Vec<Repeated>,
    trees: Vec<(Site, String)>,
}

#[derive(Default)]
struct Names {
    holders: Holders,
    memo: Memo,
    /// The functions whose tables are known, or that take locks: their other calls add nothing.
    settled: HashSet<u32>,
}

#[derive(Default)]
pub struct IoInLoop(Mutex<BTreeMap<String, Found>>);

fn per_target(view: &View, around: u32, call: u32) -> bool {
    arguments(view, call).iter().any(|argument| {
        chain(view, *argument).last().is_some_and(|base| {
            let text = view
                .text(*base)
                .trim_start_matches(['&', '*'])
                .trim_start_matches("mut ");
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

fn only_queries(view: &View, call: u32, names: &mut Names) -> Option<(String, Tables)> {
    let function = outer_function(view, call).filter(|function| !names.settled.contains(function))?;
    let locks = takes_locks(view, function);
    if !locks && !other_work(view, function, call).is_empty() {
        return None;
    }
    names.settled.insert(function);
    if locks {
        return None;
    }
    let (writes, reads) = (written_tables(view, function), read_tables(view, function));
    let tables = Tables {
        writes,
        reads,
        inserts: inserted_tables(view, function),
    };
    Some((names.holders.of(view, call)?, tables))
}

fn functions_called(view: &View, around: u32) -> Vec<String> {
    calls(view, around)
        .into_iter()
        .filter_map(|call| called(view, call))
        .collect()
}

fn direct(view: &View, call: u32, library: Library) -> Option<Direct> {
    let around = looped(view, call, true)?;
    let statement = batchable(view, around, call, library)?;
    let last = callee(view, call).unwrap_or_default();
    let message = format!("`{last}` runs on every pass of the loop, {}", statement.advice(library));
    Some(Direct {
        site: Site::of(view, call),
        message,
        beside: other_work(view, around, call),
        reads: read_table(view, call),
        writes: written_table(view, call),
        list: walked_parameter(view, around, call),
        calls: functions_called(view, around),
        inserted: written_table(view, call).filter(|_| statement == Statement::Insert),
        inserts: inserted_tables(view, around),
        id_given_to: match statement {
            Statement::Insert => new_id_given_to(view, around, call),
            _ => Vec::new(),
        },
    })
}

fn taken_from_the_item(view: &View, around: u32, on: u32) -> bool {
    let (mut open, mut seen) = (vec![on], HashSet::new());
    while let Some(node) = open.pop().filter(|_| seen.len() < STEPS) {
        for name in view.below(node).filter(|inner| view.kind(*inner) == "identifier") {
            if loop_bound(view, around, view.text(name)) {
                return true;
            }
            if let Origin::Value(value) = origin(view, name, view.text(name))
                && within(view, around, value)
                && seen.insert(value)
            {
                open.push(value);
            }
        }
    }
    false
}

fn repeated(view: &View, call: u32) -> Option<Repeated> {
    let around = looped(view, call, false).filter(|around| worth_it(view, *around, call))?;
    let given = arguments(view, call)
        .into_iter()
        .flat_map(|argument| view.below(argument));
    let given: Vec<u32> = given.filter(|inner| view.kind(*inner) == "identifier").collect();
    if receiver(view, call).is_some_and(|on| taken_from_the_item(view, around, on))
        || feeds_the_next_pass(view, around, &given)
    {
        return None;
    }
    Some(Repeated {
        target: called(view, call)?,
        site: Site::called(view, call),
        varying: varying_arguments(view, around, call),
        passed_on: passed_on(view, call),
        ordered: one_of_several_actions(view, around, call, None),
        after_a_failure: after_a_failure_that_skips(view, around, call),
        beside: other_work(view, around, call),
        writes: written_tables(view, around),
        reads: read_tables(view, around),
        keeps_new_id: keeps_new_id(view, around, call) || binds_new_id(view, around, call),
        list: walked_parameter(view, around, call),
        calls: functions_called(view, around),
        inserts: inserted_tables(view, around),
        id_given_to: new_id_given_to(view, around, call),
    })
}

impl IoInLoop {
    fn keep(&self, file: &SourceFile, found: Found) {
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }
}

impl crate::engine::FileRule for IoInLoop {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let view = View::of(file);
        if skipped_file(file) {
            return;
        }
        let facts = Facts::of(file);
        if embedded(&view) {
            return self.keep(
                file,
                Found {
                    facts,
                    ..Found::default()
                },
            );
        }
        let functions = view
            .all()
            .filter(|node| view.kind(*node) == "function_item" && !in_test(&view, *node));
        let declared = functions.filter_map(|function| declared(&view, function)).collect();
        let mut found = Found {
            declared,
            facts,
            ..Found::default()
        };
        let mut names = Names::default();
        let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
        for call in calls.filter(|call| !in_test(&view, *call)) {
            found.given.extend(given(&view, call));
            let Some(library) = library(&view, call) else {
                found.repeated.extend(repeated(&view, call));
                found.trees.extend(tree::grown(&view, call));
                found.relays.extend(relay::relay(&view, call, &mut names));
                continue;
            };
            found.querying.extend(only_queries(&view, call, &mut names));
            found.helpers.extend(named_helper(&view, call, library, &mut names));
            found.direct.extend(direct(&view, call, library));
        }
        self.keep(file, found);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.lock().map_or_default(|mut files| std::mem::take(&mut *files));
        judge::judge(files, out);
    }
}
