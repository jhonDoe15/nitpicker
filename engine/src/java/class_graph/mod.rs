//! `java-class-edges --out <file> <class folder>...`: the class dependency graph of the class files in the folders,
//! written as the lines `jdeps -verbose:class -filter:none` prints for them (`   <from> -> <to>   classes`), without
//! a JVM. Exit status 3 leaves the graph to jdeps (a class file the engine cannot read).
use std::fmt::Write as _;

mod reader;
mod signature;
#[cfg(test)]
mod tests;

use rayon::prelude::*;
use std::path::{Path, PathBuf};

const SKIPPED: [&str; 1] = ["module-info.class"];

fn hand_back(why: &str) -> ! {
    crate::engine::stop::stop(
        crate::cli::args::HANDED_BACK,
        &format!("nitpicker-engine: java-class-edges: {why}"),
    )
}

fn class_files(folder: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(folder)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.ends_with(".class") && !SKIPPED.contains(&name))
        })
        .map(walkdir::DirEntry::into_path)
        .collect()
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-class-edges", args);
    let (mut out, mut folders) = (None, Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            _ => folders.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    let out = arguments.required(out, "--out");
    let mut text = String::new();
    for folder in &folders {
        if !folder.is_dir() {
            hand_back(&format!("{} is not a folder", folder.display()));
        }
        let files = class_files(folder);
        let read: Result<Vec<_>, String> = files
            .par_iter()
            .map(|path| {
                let bytes =
                    std::fs::read(path).map_err(|problem| format!("cannot read {}: {problem}", path.display()))?;
                reader::edges_of(&bytes).map_err(|_| format!("cannot read the class file {}", path.display()))
            })
            .collect();
        let mut classes = read.unwrap_or_else(|why| hand_back(&why));
        classes.sort_by(|first, second| first.0.cmp(&second.0));
        for (from, targets) in classes {
            for to in targets {
                let _ = writeln!(text, "   {from} -> {to}   classes");
            }
        }
    }
    crate::cli::args::write(&out, &text);
}
