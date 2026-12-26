//! The effects analysis of compiled classes: which methods reach database, remote or message I/O, and the rules
//! built on that. A port, file for file, of the Java pass that ran on ASM (`languages/java/gradle/effects`, removed
//! in #3160 once this was the only path) onto the node lists and frames of `java::bytecode`; it gave the same
//! `effects.json` for the same module.
//!
//! `nitpicker-engine effects <request.json>` analyses every module of a build in one process; each class file is
//! decoded and its frames are computed once, whatever number of modules see it. `effects --input <input.txt>
//! --output <effects.json> [--dump <file>]` runs one module from an input file (lines `main`, `classpath`, ...).
//!
//! In a build session (`build::session`) each module is a request of its own, answered after the modules it reads
//! from.
//!
//! A run of one module is the Java pass's: the classes of a dependency are classified with the class path of the
//! module that is being analysed. In a run of a whole build each class is summarised once, in the view of the
//! module that compiled it, and the modules that depend on it read that (`build`); `--debug effects-view=consumer`
//! analyses every module on its own as the Java pass did, for comparing the two. A dependency that no module of
//! the request compiled (a run of some modules of a build, or modules on another JDK, which get a run of their
//! own) is analysed in the view of the module that uses it, as before.
//!
//! Known differences from the Java pass:
//! - a value with three or more producers lists them in node order, where ASM's hash set follows identity hash
//!   codes; the Java pass is not stable there either (`frames::source`);
//! - a class the module's class path lacks is looked up in the JDK the engine is pointed at (`--jdk` or
//!   `JAVA_HOME`), where the Java pass asks the JVM it runs on, which also has the pass and ASM on its class path;
//! - a library class ASM can read the header of but not the members of is unreadable here;
//! - an SMAP with a number that does not fit an `int` is read without that row, where the Java pass stops;
//! - a `.jar` that is no zip archive holds no classes here; the Java pass stops without a report;
//! - an accumulator's name is cut at its first `$`; the Java pass keeps what follows a line break after it.
//! - a `return` of an object that no path reaches (no frame) gives no producers to `AsyncMethodDoesBlockingWork` and
//!   to the idempotency test of `RetryWithoutIdempotency`, where the Java pass stops with an exception.
//! - `HashMap` and `HashSet` order is copied by `jdk` (buckets of the spread hash, then insertion order), but not a
//!   bucket that the JDK turns into a tree or that makes it grow early (eight or more keys in one bucket);
//! - a getter named only `get` or `is`, an `@EntityGraph` path of only dots, and a helper that `LazyRelation` sees
//!   call itself with its arguments swapped give no row here, where the Java pass stops with an exception;
//! - `batchFetchSize` is read with ASCII digits only; `Integer.parseInt` also takes other decimal digits;
//! - case mapping and `\p{Lu}` use the Unicode version of Rust's tables, which can be newer than the JDK's.
mod auth;
mod batch;
mod build;
pub mod classes;
mod deleted;
mod dump;
pub mod flow;
pub mod frames;
mod futures;
mod graphql;
mod inheritance;
pub mod jdk;
mod jobs;
mod jpa;
pub mod kinds;
mod left_out_day;
mod lost_update;
mod memo;
mod races;
mod reactive;
mod report;
mod request;
mod retries;
mod rows;
mod rules;
pub mod scopes;
mod size;
mod stale;
pub(crate) mod starts;
mod writes;

pub use build::session::UNITS as SESSION_UNITS;

use build::Build;
use build::release::Held;
use classes::index::ClassIndex;
use classes::path::ClassPath;
use classes::store::{Loaded, Store};
use flow::method::Budget;
use flow::program::Program;
use kinds::imports::{Exported, Which};
use rayon::prelude::*;
use report::Report;
use request::{Module, Request};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// One module's place in the build: what the modules it depends on found out, by position.
struct View<'a> {
    build: &'a Build,
    at: usize,
    summaries: &'a dyn Fn(usize) -> Option<Arc<Exported>>,
}

impl View<'_> {
    /// What the module that compiled a class of a dependency entry found out about it; `origin` is where `load`
    /// read the class from.
    fn home(&self, entry: &str, origin: &str) -> Option<Arc<Exported>> {
        let resource = origin
            .strip_prefix(entry)
            .unwrap_or(origin)
            .trim_start_matches(['!', '/']);
        (self.summaries)(self.build.home(self.at, entry, resource)?)
    }
}

fn fail(message: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine effects: {message}"));
}

/// `Effects.classFile`, on the last part of a path or entry name.
fn class_file(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    file.ends_with(".class") && file != "module-info.class" && file != "package-info.class"
}

/// `Effects.load`: the classes of a folder in path order, or of a jar in entry order. `None` is a class ASM
/// cannot read.
fn load(store: &Store, source: &str) -> Vec<(String, Option<Arc<Loaded>>)> {
    let path = Path::new(if source.is_empty() { "." } else { source });
    if path.is_file()
        && path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().ends_with(".jar"))
    {
        let Some(jar) = store.jar(path) else { return Vec::new() };
        let opened = store.opened(source);
        let entries = jar.names.iter().filter(|name| class_file(name));
        let read = |name: &String| {
            let origin = format!("{source}!{name}");
            let loaded = store.loaded(&opened, &origin, || jar.read(name));
            (origin, loaded)
        };
        return entries.map(read).collect();
    }
    if !path.is_dir() {
        return Vec::new();
    }
    let walked = walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    let mut files: Vec<_> = walked.filter(|file| class_file(&file.to_string_lossy())).collect();
    files.sort_by(|first, second| {
        first
            .as_os_str()
            .as_encoded_bytes()
            .cmp(second.as_os_str().as_encoded_bytes())
    });
    let opened = store.opened(source);
    let read = |file: &std::path::PathBuf| {
        let origin = file.to_string_lossy().into_owned();
        let loaded = store.loaded(&opened, &origin, || std::fs::read(file).ok());
        (origin, loaded)
    };
    files.par_iter().map(read).collect()
}

fn index_of(store: &Arc<Store>, module: &Module, view: &View<'_>, report: &mut Report) -> ClassIndex {
    let lookup: Vec<&str> = module
        .main
        .iter()
        .chain(&module.classpath)
        .chain(&module.dependency)
        .map(String::as_str)
        .collect();
    let behind: Vec<&str> = view.build.behind(view.at).iter().map(|entry| &**entry).collect();
    let mut index = ClassIndex::new(ClassPath::new(store.clone(), &lookup, &behind));
    for (source, external) in module.loads() {
        for (origin, loaded) in load(store, source) {
            match loaded {
                Some(loaded) if external => index.add_external(loaded, view.home(source, &origin).as_ref()),
                Some(loaded) => {
                    index.add_project(loaded);
                    report.classes += 1;
                }
                None => {
                    if !external {
                        report.skipped += 1;
                        report.unread.push(origin.clone());
                    }
                    eprintln!("Effects skipped {origin}: {}", report::UNREAD);
                }
            }
        }
    }
    index
}

/// The frames and lines of every method, worked out on all cores before the single-threaded rules ask for them.
/// Not those of the classes whose summaries are read from another module: few rules look inside them.
fn prepare(index: &ClassIndex) {
    let analysed = |loaded: &&Arc<Loaded>| index.imported(&loaded.class.name).is_none();
    let classes: Vec<&Arc<Loaded>> = index.project_classes().iter().filter(analysed).collect();
    classes.par_iter().for_each(|loaded| {
        for method in 0..loaded.class.methods.len() {
            loaded.analysis(method);
            loaded.method_lines(method);
        }
    });
}

/// What the module found out about its own classes, for the modules that depend on it. The writes a retry repeats
/// are summarised here when no rule of the module asked for them.
fn export(program: &Program, sums: rules::Sums) -> Exported {
    let mut exported = Exported::default();
    exported.set(Which::Kinds, sums.kinds.export(program));
    let writes = sums.writes.unwrap_or_else(|| rules::retry_write::writes(program));
    exported.set(Which::Writes, writes.export(program));
    exported.set(Which::Events, sums.events.export(program));
    if let Some(starts) = sums.starts {
        exported.set(Which::Starts, starts.export(program));
    }
    exported
}

/// `Effects.main` for one module: its `effects.json`, the debug dump when one is asked for, and what the modules
/// that depend on it read.
fn analyse(store: &Arc<Store>, module: &Module, view: &View<'_>) -> (String, Option<String>, Option<Exported>) {
    let mut report = Report::default();
    let index = Rc::new(index_of(store, module, view, &mut report));
    prepare(&index);
    let budget = Rc::new(Budget::begin(module.number("timeBudgetSeconds")));
    let program = Program::new(index.clone(), budget.clone());
    let sums = rules::run(&program, &mut report, module, view.build.used(view.at));
    report.unreadable_libraries = index.unreadable();
    let (missing, total) = index.supertype_coverage();
    report.note(
        "unresolved",
        vec![("supertypes", missing.into()), ("total", total.into())],
    );
    let degraded = vec![
        ("oversizedMethods", budget.oversized_methods().into()),
        ("timeBudgetExceeded", budget.expired().into()),
    ];
    report.note("degraded", degraded);
    if crate::engine::settings::debugging("effects-sizes") {
        let roots = module
            .main
            .iter()
            .chain(&module.dependency)
            .chain(&module.resources)
            .cloned()
            .collect();
        write(
            &format!("{}.sizes.tsv", module.output),
            &size::probe(&program, roots, &mut report),
        );
    }
    let json = report.to_json();
    let dump = module.dump.as_ref().map(|_| dump::text(&program, &sums.kinds));
    (json, dump, view.build.used(view.at).then(|| export(&program, sums)))
}

fn write(path: &str, text: &str) {
    if let Some(folder) = Path::new(path).parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    std::fs::write(path, text).unwrap_or_else(|error| fail(&format!("cannot write {path}: {error}")));
}

fn emit(module: &Module, json: &str, dump: Option<String>) {
    write(&module.output, json);
    if let (Some(path), Some(text)) = (&module.dump, dump) {
        write(path, &text);
    }
}

fn consumer_view() -> bool {
    match crate::engine::settings::debug_value("effects-view") {
        None => false,
        Some("consumer") => true,
        Some(other) => fail(&format!("--debug effects-view takes consumer, not {other:?}")),
    }
}

fn request(args: &[String]) -> Request {
    let read = |path: &str| {
        std::fs::read_to_string(path).unwrap_or_else(|error| fail(&format!("cannot read {path}: {error}")))
    };
    if let [file] = args {
        return serde_json::from_str(&read(file))
            .unwrap_or_else(|error| fail(&format!("{file} is not a request: {error}")));
    }
    let mut module: Option<Module> = None;
    let (mut output, mut dump) = (None, None);
    for pair in args.chunks(2) {
        match pair {
            [flag, value] if flag == "--input" => module = Some(Module::from_input(&read(value))),
            [flag, value] if flag == "--output" => output = Some(value.clone()),
            [flag, value] if flag == "--dump" => dump = Some(value.clone()),
            _ => fail(
                "usage: effects <request.json> | effects --input <input.txt> --output <effects.json> [--dump <file>]",
            ),
        }
    }
    let (Some(module), Some(output)) = (module, output) else {
        fail("--input and --output are both needed")
    };
    Request {
        modules: vec![Module { output, dump, ..module }],
    }
}

pub fn run(args: &[String]) {
    let request = request(args);
    let store = Arc::new(Store::default());
    let build = if consumer_view() {
        Build::apart(request.modules.len())
    } else {
        Build::of(&store, &request.modules)
    };
    let held = Held::new(&build, &request.modules);
    let stats = crate::engine::settings::debug_value("effects-stats");
    build.each(|at| {
        let module = &request.modules[at];
        let summaries = |home| held.summary(home);
        let (json, dump, found) = analyse(
            &store,
            module,
            &View {
                build: &build,
                at,
                summaries: &summaries,
            },
        );
        emit(module, &json, dump);
        if let Some(found) = found {
            held.keep(at, found);
        }
        if held.done(&store, at) {
            crate::release_freed_memory();
        }
        if stats.is_some() {
            held.record(&store, at);
        }
    });
    if let Some(path) = stats {
        write(path, &held.stats(&store).to_string());
    }
}
