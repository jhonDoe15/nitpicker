//! What a call site of the pruning view reads, on a walk whose steps each pass a literal on to several calls of the
//! next step (`tests/fixtures/effects/src/walks`): keeping every read repeated a step's reads once per path to it,
//! the product of the calls on the way, which ran a large code base out of memory.
use super::{Read, Seen, Summaries, Trace, each};
use std::borrow::Cow;
use crate::java::effects::build::Build;
use crate::java::effects::build::release::Held;
use crate::java::effects::classes::store::Store;
use crate::java::effects::flow::method::Budget;
use crate::java::effects::flow::program::Program;
use crate::java::effects::report::Report;
use crate::java::effects::request::Module;
use crate::java::effects::{View, index_of, prepare};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// The program of a fixture module compiled against `stubs`, as one module of a run sees it.
fn program(main: &str) -> Program {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = |name: &str| root.join(name).to_string_lossy().into_owned();
    let module = Module { main: vec![folder(main)], classpath: vec![folder("stubs")], ..Module::default() };
    let (store, build) = (Arc::new(Store::default()), Build::apart(1));
    let held = Held::new(&build, std::slice::from_ref(&module));
    let view = View { build: &build, at: 0, held: &held };
    let index = Rc::new(index_of(&store, &module, &view, &mut Report::default()));
    prepare(&index);
    Program::new(index, Rc::new(Budget::begin(0)))
}

/// Each summary is read once per site: the four steps, the four marks and the lookup are all a site of the walk can
/// read, where keeping every read gave thousands for each call into the walk.
#[test]
fn a_site_reads_each_summary_once() {
    let program = program("walks");
    let summaries = Summaries::pruning(Box::new(super::by_kind));
    summaries.compute(&program);
    assert!(summaries.longest.get() <= 9, "{}", summaries.longest.get());
}

/// A read of the summary of `key` at `len`.
fn seen(key: &str, len: usize) -> Seen {
    Seen { key: key.into(), target: (key.into(), "run".into(), "()V".into()), len }
}

/// The key and length of each summary a trace holds, in the order it read them.
fn listed(reads: &[Read]) -> Vec<(String, usize)> {
    each(reads).map(|seen| (seen.key.clone(), seen.len)).collect()
}

/// A summary read twice is kept once at the shorter length: it changed since the first read only if it is longer now
/// than that.
#[test]
fn a_summary_read_twice_keeps_the_shorter_length() {
    let mut trace = Trace::default();
    trace.record(Cow::Owned(seen("a", 3)));
    trace.record(Cow::Owned(seen("b", 2)));
    trace.record(Cow::Owned(seen("a", 1)));
    assert_eq!(listed(&trace.reads), [("a".into(), 1), ("b".into(), 2)]);
}

/// An entry a site takes in twice is held once and by reference; flattening it for a caller's entry merges its reads
/// with the caller's own at the shorter length.
#[test]
fn an_entry_is_taken_in_once_and_flattened_for_a_caller() {
    let entry: std::rc::Rc<[Seen]> = vec![seen("a", 2), seen("c", 4)].into();
    let mut trace = Trace::default();
    trace.record(Cow::Owned(seen("a", 1)));
    trace.take_in(&entry);
    trace.take_in(&entry);
    assert_eq!(trace.reads.len(), 2);
    assert!(matches!(&trace.reads[1], Read::Entry(held) if std::rc::Rc::ptr_eq(held, &entry)));
    let flat = trace.flat();
    let flat: Vec<(String, usize)> = flat.iter().map(|seen| (seen.key.clone(), seen.len)).collect();
    assert_eq!(flat, [("a".into(), 1), ("c".into(), 4)]);
}
