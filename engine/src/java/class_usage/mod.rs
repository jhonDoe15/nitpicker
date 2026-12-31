mod class_names;
#[cfg(test)]
mod tests;

use rayon::prelude::*;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const PROCESSOR_SERVICE: &str = "META-INF/services/javax.annotation.processing.Processor";

type Entries = Option<Vec<String>>;

fn texts(value: Option<&Value>) -> Vec<String> {
    let items = value.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    items.iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The class files under a folder, or nothing where Node has to look itself: a folder that cannot be listed, a
/// linked folder, which Node follows, or a name that is not UTF-8.
fn class_files(directory: &Path) -> Option<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = vec![directory.to_path_buf()];
    if !directory.exists() {
        return Some(found);
    }
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).ok()? {
            let entry = entry.ok()?;
            let (kind, path) = (entry.file_type().ok()?, entry.path());
            let name = entry.file_name().into_string().ok()?;
            if kind.is_symlink() && path.is_dir() {
                return None;
            } else if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && name.ends_with(".class") {
                found.push(path);
            }
        }
    }
    Some(found)
}

fn entries(archive: &Path) -> Option<Entries> {
    if std::fs::metadata(archive).ok()?.is_dir() {
        let names = class_files(archive)?.into_iter().map(|file| {
            let relative = file.strip_prefix(archive).ok()?;
            Some(relative.to_str()?.replace('\\', "/"))
        });
        return Some(names.collect());
    }
    let zip = std::fs::File::open(archive)
        .ok()
        .and_then(|file| zip::ZipArchive::new(std::io::BufReader::new(file)).ok());
    Some(zip.and_then(|zip| {
        zip.file_names()
            .map(|name| name.ok().map(|name| name.into_owned()))
            .collect()
    }))
}

fn referenced(directories: &[String]) -> Option<HashSet<String>> {
    let listed: Option<Vec<_>> = directories
        .iter()
        .map(|directory| class_files(Path::new(directory)))
        .collect();
    let files: Vec<PathBuf> = listed?.into_iter().flatten().collect();
    files
        .par_iter()
        .map(|file| Some(class_names::of(&std::fs::read(file).ok()?)))
        .try_reduce(HashSet::new, |mut all, names| {
            all.extend(names);
            Some(all)
        })
}

struct Report {
    path: String,
    directories: Vec<String>,
    declared: Vec<Vec<String>>,
}

fn report(path: &str) -> Option<Report> {
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    value.get("classDirectories")?;
    let declared = value.get("declared").and_then(Value::as_array)?;
    Some(Report {
        path: path.to_owned(),
        directories: texts(value.get("classDirectories")),
        declared: declared.iter().map(|entry| texts(entry.get("archivePaths"))).collect(),
    })
}

fn usage(reports: &[String]) -> Map<String, Value> {
    let reports: Vec<Report> = reports.par_iter().filter_map(|path| report(path)).collect();
    let archives: HashSet<&String> = reports
        .iter()
        .flat_map(|report| report.declared.iter().flatten())
        .collect();
    let listed: HashMap<&String, Entries> = archives
        .into_par_iter()
        .filter_map(|archive| Some((archive, entries(Path::new(archive))?)))
        .collect();
    let used = reports.par_iter().filter_map(|report| {
        let names = referenced(&report.directories)?;
        if report
            .declared
            .iter()
            .flatten()
            .any(|archive| !listed.contains_key(archive))
        {
            return None;
        }
        let uses = |archive: &String| match listed.get(archive) {
            Some(Some(entries)) => entries
                .iter()
                .any(|entry| entry == PROCESSOR_SERVICE || names.contains(entry)),
            _ => true,
        };
        let used: Vec<bool> = report.declared.iter().map(|paths| paths.iter().any(uses)).collect();
        Some((report.path.clone(), Value::from(used)))
    });
    used.collect::<Vec<_>>().into_iter().collect()
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-class-usage", args);
    let (mut reports, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--reports" => reports = Some(arguments.value("--reports")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let reports = crate::cli::args::lines(&arguments.required(reports, "--reports"));
    let out = arguments.required(out, "--out");
    crate::cli::args::write(&out, &Value::Object(usage(&reports)).to_string());
}
