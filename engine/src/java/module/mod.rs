//! `java-module <request.json>`: every rule family of one Java source set (or of the sets of one module) in one
//! process. The request names each family with the arguments its own command takes and writes the files that
//! command writes. The `java` families and `java-structure` share one visit, which outlines each file once for all of
//! them (`shared`). The other families run after it, each as its own command would. A family that stops (a usage
//! error, a hand-back to the tool it replaces) or panics is listed in the hand-back file with the exit status its
//! own command would have given; the others' files stand. `--debug module-view=separate` runs every family as its
//! own command would, one after another. `--session <inbox>` hands the request to the build session serving that
//! inbox (`engine::session`) and serves it in this process when there is none, it ended or it could not serve it.
use crate::cli::args;
use crate::engine::encoding::Charset;
use crate::engine::report;
use crate::engine::session::Served;
use crate::engine::stop::{self, Stop};
use crate::java::structure;
use request::{Command, Family, ModuleRequest};
use std::time::Instant;

pub mod request;
mod shared;
pub mod unit;

pub fn run(rest: &[String]) {
    let mut arguments = args::Args::new("java-module", rest);
    let (mut path, mut session) = (None, None);
    while let Some(argument) = arguments.next() {
        if argument == "--session" {
            session = Some(arguments.value("--session"));
            continue;
        }
        if path.is_some() {
            arguments.unknown(&argument);
        }
        path = Some(arguments.positional(argument));
    }
    let path = arguments.required(path, "<request.json>");
    request::refuse_request_flags().unwrap_or_else(|problem| args::fail(&format!("java-module: {problem}")));
    if let Some(folder) = session {
        match crate::engine::session::inbox::submit(std::path::Path::new(&folder), unit::SUFFIX, &args::read(&path)) {
            Ok(()) => return eprintln!("java-module: served by the session in {folder}"),
            Err(reason) => eprintln!("java-module: {reason}; serving the request in this process"),
        }
    }
    eprintln!("{}", serve(&path).line);
}

/// The module request in the file `path`; its families share what one of them finds out about a class path entry.
fn requested(path: &str) -> request::ModuleRequest {
    let mut module = request::read(&args::read(path))
        .unwrap_or_else(|problem| args::fail(&format!("java-module: {path}: {problem}")));
    let looked = std::sync::Arc::<crate::java::types::index::entries::Looked>::default();
    module
        .families
        .iter_mut()
        .for_each(|family| family.request.looked = looked.clone());
    module
}

/// Serves the module request in the file `path`: every family writes its files and the hand-back file is written.
pub fn serve(path: &str) -> Served {
    let module = requested(path);
    let started = Instant::now();
    crate::java::types::index::entries::keep();
    let mut served = Served::default();
    let stops = if crate::engine::settings::debug_value("module-view") == Some("separate") {
        separate(&module, &mut served)
    } else {
        together(&module, &mut served)
    };
    let handed: Vec<serde_json::Value> = module
        .families
        .iter()
        .zip(&stops)
        .filter_map(|(family, stopped)| {
            let stopped = stopped.as_ref()?;
            Some(serde_json::json!({
                "name": family.name,
                "command": family.command.name(),
                "status": stopped.status,
                "reason": stopped.line,
            }))
        })
        .collect();
    let count = handed.len();
    let written = report::facts("java-module", Vec::new(), serde_json::json!({ "families": handed }));
    args::write(&module.hand_back, &format!("{written}\n"));
    served.line = format!(
        "java-module: {} families, {count} handed back; {:.0} ms",
        module.families.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
    served
}

/// Times `work` as the part named `name`.
fn timed<R>(served: &mut Served, name: &str, work: impl FnOnce() -> R) -> R {
    let started = Instant::now();
    let result = work();
    served
        .parts
        .push((name.to_string(), started.elapsed().as_millis() as u64));
    result
}

/// Each family as its own command, one after another.
fn separate(module: &ModuleRequest, served: &mut Served) -> Vec<Option<Stop>> {
    let alone =
        |family: &Family| stop::family(|| family.command.run_alone(&family.arguments, family.request.clone())).err();
    module
        .families
        .iter()
        .map(|family| timed(served, &family.name, || alone(family)))
        .collect()
}

/// The `java` families and the first `java-structure` family in shared visits, one per character set, then the
/// rest.
fn together(module: &ModuleRequest, served: &mut Served) -> Vec<Option<Stop>> {
    let families = &module.families;
    let mut stops: Vec<Option<Stop>> = families.iter().map(|_| None).collect();
    let (mut java, mut structure, mut alone) = (Vec::new(), None, Vec::new());
    for (at, family) in families.iter().enumerate() {
        match family.command {
            Command::Java => match timed(served, &format!("{} setup", family.name), || {
                stop::family(|| java_lens(family))
            }) {
                Ok(Some(lens)) => java.push((at, lens)),
                Ok(None) => {}
                Err(stopped) => stops[at] = Some(stopped),
            },
            Command::Structure if structure.is_none() => match stop::family(|| structure::prepare(&family.arguments)) {
                Ok(call) => structure = Some((at, call)),
                Err(stopped) => stops[at] = Some(stopped),
            },
            _ => alone.push(at),
        }
    }
    for encoding in encodings(&java, structure.is_some()) {
        let lenses = java.iter().filter(|(_, lens)| lens.call.options.encoding == encoding);
        let structure = if encoding.is_none() { structure.take() } else { None };
        let started = Instant::now();
        for (at, stopped) in shared_visit(&lenses.collect::<Vec<_>>(), structure, served) {
            stops[at] = stopped;
        }
        let took = started.elapsed().as_millis() as u64;
        served.parts.push(("shared visit".to_string(), took));
    }
    for at in alone {
        let family: &Family = &families[at];
        stops[at] = timed(served, &family.name, || {
            stop::family(|| family.command.run_alone(&family.arguments, family.request.clone()))
        })
        .err();
    }
    stops
}

/// The character sets the visits read the files in, each once; the structure reads them in the default one.
fn encodings(java: &[(usize, shared::JavaLens)], with_structure: bool) -> Vec<Option<Charset>> {
    let mut found = Vec::new();
    let lenses = java.iter().map(|(_, lens)| lens.call.options.encoding);
    for encoding in lenses.chain(with_structure.then_some(None)) {
        if !found.contains(&encoding) {
            found.push(encoding);
        }
    }
    found
}

/// One visit for the lenses of one character set, and what stopped each family of it.
fn shared_visit(
    lenses: &[&(usize, shared::JavaLens)],
    structure: Option<(usize, structure::Call)>,
    served: &mut Served,
) -> Vec<(usize, Option<Stop>)> {
    let calls: Vec<&shared::JavaLens> = lenses.iter().map(|(_, lens)| lens).collect();
    let most = calls.iter().map(|lens| lens.files.len()).max();
    served.files = served.files.max(most.unwrap_or(0));
    let encoding = calls.first().and_then(|lens| lens.call.options.encoding);
    let answers = shared::visit(&calls, structure.as_ref().map(|(_, call)| call), encoding);
    let mut stops = Vec::new();
    for ((at, lens), result) in lenses.iter().zip(answers.java) {
        let since = (lens.started, lens.listed);
        let written = result.and_then(|result| {
            let write = || crate::cli::java::write_report(&lens.call, &result, report::Format::given(), since);
            stop::family(write)
        });
        stops.push((*at, written.err()));
    }
    if let (Some((at, call)), Some(described)) = (structure, answers.structure) {
        let written = described.and_then(|described| stop::family(|| call.write(described)));
        stops.push((at, written.err()));
    }
    stops
}

/// A `java` family read from its arguments, with its files listed; `None` for `--dump`.
fn java_lens(family: &Family) -> Option<shared::JavaLens> {
    let started = Instant::now();
    let (call, only) = crate::cli::java::prepare(&family.arguments, family.request.clone())?;
    let files = crate::cli::java::files_of(&call);
    Some(shared::JavaLens {
        call,
        only,
        files,
        started,
        listed: started.elapsed(),
    })
}
