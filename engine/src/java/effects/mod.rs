//! The effects analysis of compiled classes: which methods reach database, remote or message I/O, and the rules
//! built on that. A port of the Java pass in `languages/java/gradle/effects`, file for file, onto the node lists
//! and frames of `java::bytecode`, so that the two give the same `effects.json` for the same module.
//!
//! `nitpicker-engine effects <request.json>` analyses every module of a build in one process; each class file is
//! decoded and its frames are computed once, whatever number of modules see it. `effects --input <input.txt>
//! --output <effects.json> [--dump <file>]` runs one module from an input file of the Java pass.
//!
//! Each module is analysed in its own view, as the Java pass does: the classes of a dependency are classified
//! with the class path of the module that is being analysed.
//!
//! Known differences from the Java pass:
//! - a value with three or more producers lists them in node order, where ASM's hash set follows identity hash
//!   codes; the Java pass is not stable there either (`frames::source`);
//! - a class the module's class path lacks is looked up in the JDK the engine is pointed at (`--jdk` or
//!   `JAVA_HOME`), where the Java pass asks the JVM it runs on, which also has the pass and ASM on its class path;
//! - a library class ASM can read the header of but not the members of is unreadable here;
//! - an SMAP with a number that does not fit an `int` is read without that row, where the Java pass stops;
//! - a method with `jsr` or `ret` (class files older than Java 6) gets no frames, as `java::bytecode` refuses
//!   subroutines, so it gives no rows; ASM analyses it;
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
pub mod classes;
mod deleted;
mod dump;
pub mod flow;
pub mod frames;
mod futures;
mod graphql;
mod jdk;
mod jobs;
mod jpa;
pub mod kinds;
mod memo;
mod races;
mod reactive;
mod rows;
mod report;
mod request;
mod retries;
mod rules;
pub mod scopes;
mod writes;

use classes::index::ClassIndex;
use classes::path::ClassPath;
use classes::store::{Loaded, Store};
use flow::method::Budget;
use flow::program::Program;
use rayon::prelude::*;
use report::Report;
use request::{Module, Request};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

fn fail(message: &str) -> ! {
    eprintln!("nitpicker-engine effects: {message}");
    std::process::exit(2);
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
    if path.is_file() && path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(".jar")) {
        let Some(jar) = store.jar(path) else { return Vec::new() };
        let entries = jar.names.iter().filter(|name| class_file(name));
        return entries
            .map(|name| (format!("{source}!{name}"), store.loaded(&format!("{source}!{name}"), || jar.read(name))))
            .collect();
    }
    if !path.is_dir() {
        return Vec::new();
    }
    let walked = walkdir::WalkDir::new(path).into_iter().filter_map(Result::ok).map(walkdir::DirEntry::into_path);
    let mut files: Vec<_> = walked.filter(|file| class_file(&file.to_string_lossy())).collect();
    files.sort_by(|first, second| first.as_os_str().as_bytes().cmp(second.as_os_str().as_bytes()));
    let read = |file: &std::path::PathBuf| {
        let origin = file.to_string_lossy().into_owned();
        let loaded = store.loaded(&origin, || std::fs::read(file).ok());
        (origin, loaded)
    };
    files.par_iter().map(read).collect()
}

fn index_of(store: &Arc<Store>, module: &Module, report: &mut Report) -> ClassIndex {
    let lookup: Vec<String> = module.main.iter().chain(&module.classpath).chain(&module.dependency).cloned().collect();
    let mut index = ClassIndex::new(ClassPath::new(store.clone(), &lookup));
    let sources =
        module.main.iter().map(|source| (source, false)).chain(module.dependency.iter().map(|source| (source, true)));
    for (source, external) in sources {
        for (origin, loaded) in load(store, source) {
            match loaded {
                Some(loaded) if external => index.add_external(loaded),
                Some(loaded) => {
                    index.add_project(loaded);
                    report.classes += 1;
                }
                None => {
                    if !external {
                        report.skipped += 1;
                        report.unread.push(origin.to_string());
                    }
                    eprintln!("Effects skipped {origin}: {}", report::UNREAD);
                }
            }
        }
    }
    index
}

/// The frames and lines of every method, worked out on all cores before the single-threaded rules ask for them.
fn prepare(index: &ClassIndex) {
    index.project_classes().par_iter().for_each(|loaded| {
        for method in 0..loaded.class.methods.len() {
            loaded.analysis(method);
            loaded.method_lines(method);
        }
    });
}

/// `Effects.main` for one module: its `effects.json`, and the debug dump when one is asked for.
fn analyse(store: &Arc<Store>, module: &Module) -> (String, Option<String>) {
    let mut report = Report::default();
    let index = Rc::new(index_of(store, module, &mut report));
    prepare(&index);
    let budget = Rc::new(Budget::begin(module.number("timeBudgetSeconds")));
    let program = Program::new(index.clone(), budget.clone());
    let summaries = rules::run(&program, &mut report, module);
    report.unreadable_libraries = index.unreadable();
    let (missing, total) = index.supertype_coverage();
    report.note("unresolved", vec![("supertypes", missing.into()), ("total", total.into())]);
    let degraded =
        vec![("oversizedMethods", budget.oversized_methods().into()), ("timeBudgetExceeded", budget.expired().into())];
    report.note("degraded", degraded);
    let json = report.to_json();
    (json, module.dump.as_ref().map(|_| dump::text(&program, &summaries)))
}

fn write(path: &str, text: &str) {
    if let Some(folder) = Path::new(path).parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    std::fs::write(path, text).unwrap_or_else(|error| fail(&format!("cannot write {path}: {error}")));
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
    let (Some(module), Some(output)) = (module, output) else { fail("--input and --output are both needed") };
    Request { modules: vec![Module { output, dump, ..module }] }
}

pub fn run(args: &[String]) {
    let request = request(args);
    let store = Arc::new(Store::default());
    request.modules.par_iter().for_each(|module| {
        let (json, dump) = analyse(&store, module);
        write(&module.output, &json);
        if let (Some(path), Some(text)) = (&module.dump, dump) {
            write(path, &text);
        }
    });
}
