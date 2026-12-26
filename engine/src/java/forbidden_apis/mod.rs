//! `forbidden-apis --signatures <file> --out <report> [--classpath <list>]... <class folder>...`: the check of the
//! forbiddenapis tool (`de.thetaphi:forbiddenapis` 3.10, Apache-2.0) on the class files of the folders, against
//! nitpicker's signatures file, without a JVM. It writes what the tool prints (`ERROR: Forbidden ...` and the
//! `  in <class> (<where>)` line that belongs to it) for the guard reader (`languages/java/guards/forbidden-apis.mts`).
//!
//! Classes are looked up as the tool's class loader does: the JDK (`--jdk`), the class path in order, then the
//! folders. Exit status 0 means the report is written, 3 that the engine leaves the check to the tool: a signature
//! it does not read (a class pattern, an `@includeBundled` line), a signature the tool rejects, a class file it cannot
//! read, or no class files at all.
//!
//! Known differences from the tool: every folder is scanned, where the tool reads the first `-d` it is given;
//! classes come out in name order, not in the order of Java's hash map, and a class in several folders is
//! reported once, from the first folder; type annotations inside method bodies are
//! not read (none of nitpicker's signatures bans an annotation type); a multi-release jar is read at its base
//! version and the `Class-Path` of a jar manifest is not followed; a line number of 0 in a `LineNumberTable` is
//! not a line (the tool reports `File.java:0`), which javac never writes.
use std::fmt::Write as _;

mod lookup;
mod report;
mod scan;
mod signatures;

use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::bytecode::extras;
use lookup::Classes;
use rayon::prelude::*;
use scan::{Checker, Scan};
use std::path::{Path, PathBuf};

const SUPPRESS_ANNOTATIONS: [&str; 1] = ["de.thetaphi.forbiddenapis.SuppressForbidden"];

fn hand_back(why: &str) -> ! {
    crate::engine::stop::stop(
        crate::cli::args::HANDED_BACK,
        &format!("nitpicker-engine: forbidden-apis: {why}"),
    )
}

fn class_files(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in folders {
        let walked = walkdir::WalkDir::new(folder)
            .follow_links(true)
            .into_iter()
            .filter_map(Result::ok);
        found.extend(
            walked
                .filter(|entry| {
                    entry.file_type().is_file() && entry.path().extension().is_some_and(|kind| kind == "class")
                })
                .map(walkdir::DirEntry::into_path),
        );
    }
    found
}

struct Checked {
    name: String,
    source: Option<String>,
    violations: Vec<report::Violation>,
}

fn check(
    path: &Path,
    classes: &Classes,
    signatures: &signatures::Signatures,
    suppress: &[String],
) -> Result<Checked, String> {
    let bytes = std::fs::read(path).map_err(|problem| format!("cannot read {}: {problem}", path.display()))?;
    let options = Options {
        skip_frames: true,
        ..Options::default()
    };
    let broken = |why: crate::java::bytecode::pool::Malformed| {
        format!("cannot read the class file {}: {}", path.display(), why.0)
    };
    let class = ClassFile::read(&bytes, options).map_err(broken)?;
    let more = extras::read(&bytes).map_err(broken)?;
    let checker = Checker::new(classes, signatures);
    let violations = Scan::new(&checker, &class, &more, suppress).run();
    Ok(Checked {
        name: class.name.replace('/', "."),
        source: class.source_file.as_ref().map(ToString::to_string),
        violations,
    })
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("forbidden-apis", args);
    let (mut signatures_file, mut out, mut class_path, mut folders) = (None, None, Vec::new(), Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--signatures" => signatures_file = Some(arguments.value("--signatures")),
            "--out" => out = Some(arguments.value("--out")),
            "--classpath" => class_path.extend(arguments.paths("--classpath")),
            _ => folders.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    let signatures_file = arguments.required(signatures_file, "--signatures");
    let out = arguments.required(out, "--out");
    let text = crate::cli::args::read(&signatures_file);
    let entries: Vec<String> = class_path
        .iter()
        .chain(&folders)
        .map(|entry| entry.to_string_lossy().into_owned())
        .collect();
    let classes = Classes::new(&entries);
    let signatures = signatures::parse(&text, &classes).unwrap_or_else(|why| hand_back(&why));
    if signatures.is_empty() {
        hand_back("the signatures file holds no signature");
    }
    crate::cli::args::write(&out, &rendered(&check_all(&folders, &classes, &signatures)));
}

fn check_all(folders: &[PathBuf], classes: &Classes, signatures: &signatures::Signatures) -> Vec<Checked> {
    let files = class_files(folders);
    if files.is_empty() {
        hand_back("no class files in the folders");
    }
    let suppress: Vec<String> = SUPPRESS_ANNOTATIONS.iter().map(ToString::to_string).collect();
    let checked: Result<Vec<Checked>, String> = files
        .par_iter()
        .map(|path| check(path, classes, signatures, &suppress))
        .collect();
    let mut checked = checked.unwrap_or_else(|why| hand_back(&why));
    checked.sort_by(|first, second| first.name.cmp(&second.name));
    checked.dedup_by(|later, earlier| later.name == earlier.name);
    checked
}

fn rendered(checked: &[Checked]) -> String {
    let errors: usize = checked.iter().map(|class| class.violations.len()).sum();
    let mut text = String::new();
    for class in checked {
        for violation in &class.violations {
            text.push_str(&report::render(&class.name, class.source.as_deref(), violation));
        }
    }
    let prefix = if errors > 0 { "ERROR: " } else { "" };
    let _ = writeln!(
        text,
        "{prefix}Scanned {} class file(s) for forbidden API invocations, {errors} error(s).",
        checked.len()
    );
    text
}
