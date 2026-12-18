//! `java-module <request.json>`: every rule family of one Java source set (or of the sets of one module) in one
//! process. The request names each family with the arguments its own command takes and writes the files that
//! command writes. The `java` families and `java-structure` share one visit: each file is outlined once and parsed
//! once (`shared`). The other families run after it, each as its own command would. A family that stops (a usage
//! error, a hand-back to the tool it replaces) or panics is listed in the hand-back file with the exit status its
//! own command would have given; the others' files stand. `--debug module-view=separate` runs every family as its
//! own command would, one after another.
use crate::cli::args;
use crate::engine::report;
use crate::engine::stop::{self, Stop};
use crate::java::structure;
use request::{Command, Family, ModuleRequest};
use std::time::Instant;

pub mod request;
mod shared;

pub fn run(rest: &[String]) {
    let mut arguments = args::Args::new("java-module", rest);
    let mut path = None;
    while let Some(argument) = arguments.next() {
        if path.is_some() {
            arguments.unknown(&argument);
        }
        path = Some(arguments.positional(argument));
    }
    let path = arguments.required(path, "<request.json>");
    request::refuse_request_flags().unwrap_or_else(|problem| args::fail(&format!("java-module: {problem}")));
    let module = request::read(&args::read(&path)).unwrap_or_else(|problem| args::fail(&format!("java-module: {path}: {problem}")));
    let started = Instant::now();
    crate::java::types::index::entries::keep();
    let stops = if crate::engine::settings::debug_value("module-view") == Some("separate") { separate(&module) } else { together(&module) };
    let handed: Vec<serde_json::Value> = module
        .families
        .iter()
        .zip(&stops)
        .filter_map(|(family, stopped)| {
            let stopped = stopped.as_ref()?;
            Some(serde_json::json!({ "name": family.name, "command": family.command.name(), "status": stopped.status, "reason": stopped.line }))
        })
        .collect();
    let count = handed.len();
    let written = report::facts("java-module", Vec::new(), serde_json::json!({ "families": handed }));
    args::write(&module.hand_back, &format!("{written}\n"));
    eprintln!("java-module: {} families, {count} handed back; {:.0} ms", module.families.len(), started.elapsed().as_secs_f64() * 1e3);
}

/// Each family as its own command, one after another.
fn separate(module: &ModuleRequest) -> Vec<Option<Stop>> {
    module.families.iter().map(|family| stop::family(|| family.command.run_alone(&family.arguments, family.request.clone())).err()).collect()
}

/// The `java` families and the first `java-structure` family in shared visits, one per character set, then the
/// rest.
fn together(module: &ModuleRequest) -> Vec<Option<Stop>> {
    let families = &module.families;
    let mut stops: Vec<Option<Stop>> = families.iter().map(|_| None).collect();
    let (mut java, mut structure, mut alone) = (Vec::new(), None, Vec::new());
    for (at, family) in families.iter().enumerate() {
        match family.command {
            Command::Java => match stop::family(|| java_lens(family)) {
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
    let mut encodings = Vec::new();
    for (_, call) in &java {
        if !encodings.contains(&call.call.options.encoding) {
            encodings.push(call.call.options.encoding);
        }
    }
    if structure.is_some() && !encodings.contains(&None) {
        encodings.push(None);
    }
    for encoding in encodings {
        let lenses: Vec<&(usize, shared::JavaLens)> = java.iter().filter(|(_, lens)| lens.call.options.encoding == encoding).collect();
        let joined = if encoding.is_none() { structure.take() } else { None };
        let calls: Vec<&shared::JavaLens> = lenses.iter().map(|(_, lens)| lens).collect();
        let answers = shared::visit(&calls, joined.as_ref().map(|(_, call)| call), encoding);
        for ((at, lens), result) in lenses.into_iter().zip(answers.java) {
            let written = |result: crate::engine::runner::RunResult| {
                stop::family(|| crate::cli::java::write_report(&lens.call, &result, report::Format::given(), (lens.started, lens.listed)))
            };
            stops[*at] = result.and_then(written).err();
        }
        if let (Some((at, call)), Some(described)) = (joined, answers.structure) {
            stops[at] = described.and_then(|described| stop::family(|| call.write(described))).err();
        }
    }
    for at in alone {
        let family: &Family = &families[at];
        stops[at] = stop::family(|| family.command.run_alone(&family.arguments, family.request.clone())).err();
    }
    stops
}

/// A `java` family read from its arguments, with its files listed; `None` for `--dump`.
fn java_lens(family: &Family) -> Option<shared::JavaLens> {
    let started = Instant::now();
    let (call, only) = crate::cli::java::prepare(&family.arguments, family.request.clone())?;
    let files = crate::cli::java::files_of(&call);
    Some(shared::JavaLens { call, only, files, started, listed: started.elapsed() })
}
