//! What a call site of the pruning view reads, on a walk whose steps each pass a literal on to several calls of the
//! next step (`tests/fixtures/effects/src/walks`): keeping every read repeated a step's reads once per path to it,
//! the product of the calls on the way, which ran a large code base out of memory.
use super::Summaries;
use crate::java::effects::build::Build;
use crate::java::effects::classes::store::Store;
use crate::java::effects::flow::method::Budget;
use crate::java::effects::flow::program::Program;
use crate::java::effects::report::Report;
use crate::java::effects::request::Module;
use crate::java::effects::{View, index_of, prepare};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

/// The program of a fixture module compiled against `stubs`, as one module of a run sees it.
fn program(main: &str) -> Program {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = |name: &str| root.join(name).to_string_lossy().into_owned();
    let module = Module { main: vec![folder(main)], classpath: vec![folder("stubs")], ..Module::default() };
    let (store, build, exported) = (Arc::new(Store::default()), Build::apart(1), [OnceLock::new()]);
    let view = View { build: &build, at: 0, exported: &exported };
    let index = Rc::new(index_of(&store, &module, &view, &mut Report::default()));
    prepare(&index);
    Program::new(index, Rc::new(Budget::begin(0)))
}

/// Each summary is read once per site: the four steps, the four marks and the lookup are all a site of the walk can
/// read, where keeping every read gave thousands for each call into the walk.
#[test]
fn a_site_reads_each_summary_once() {
    let program = program("walks");
    let summaries = Summaries::pruning();
    summaries.compute(&program);
    assert!(summaries.longest.get() <= 9, "{}", summaries.longest.get());
}
