//! `java-module` requests as the units of a build session: `<id>.java-module.json` in the inbox holds what a
//! `java-module` request file holds. The estimate counts the source files of the families once each, and the class
//! path entries they name; a class folder counts no bytes. It runs on the session's admission thread, so a source
//! folder is read only when no `--files` list of the request names a file under it: a folder that a list covers in
//! part counts as that part. The flags read here are those `cli::java::call_argument` reads paths from, and `FOLDER_VALUES`, whose
//! folders are no source folders.
use crate::cli::args;
use crate::engine::session::{Estimate, Served, Units};
use crate::java::types::index::entries;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const SUFFIX: &str = "java-module.json";

/// The flags of a family whose value can name a folder that holds none of the call's sources.
const FOLDER_VALUES: [&str; 5] = [
    "--classes",
    "--custom-rules",
    "--custom-rules-root",
    "--jdk",
    "--project",
];

pub struct JavaModules;

pub static UNITS: JavaModules = JavaModules;

impl Units for JavaModules {
    fn suffix(&self) -> &'static str {
        SUFFIX
    }

    fn check(&self) -> Result<(), String> {
        super::request::refuse_request_flags()
    }

    fn estimate(&self, request: &Path) -> Estimate {
        let Ok(text) = std::fs::read_to_string(request) else {
            return Estimate::default();
        };
        let Ok(module) = super::request::read(&text) else {
            return Estimate::default();
        };
        let mut counted = Counted::default();
        for family in &module.families {
            counted.arguments(&family.arguments);
        }
        counted.total()
    }

    fn serve(&self, request: &Path) -> Served {
        super::serve(&request.display().to_string())
    }

    fn keep(&self) {
        entries::keep();
    }

    fn evict(&self, named: &HashSet<PathBuf>, free: u64) -> (usize, u64) {
        entries::evict(named, free)
    }

    fn store(&self) -> serde_json::Value {
        let (listed, reused, dropped, kept) = entries::totals();
        let (classes, bytes) = entries::parsed();
        serde_json::json!({
            "entriesListed": listed,
            "hits": reused,
            "evictions": dropped,
            "entriesKept": kept,
            "heldMb": entries::bytes_held() >> 20,
            "classesParsed": classes,
            "classBytesParsedMb": bytes >> 20,
        })
    }

    fn store_line(&self) -> String {
        let (listed, reused, dropped, kept) = entries::totals();
        format!("entries listed {listed}, reused {reused}, dropped {dropped}, kept {kept}")
    }

    fn classes_read(&self) -> u64 {
        entries::parsed().0
    }
}

#[derive(Default)]
struct Counted {
    estimate: Estimate,
    sources: HashSet<PathBuf>,
    listed: HashSet<PathBuf>,
    folders: HashSet<PathBuf>,
}

impl Counted {
    fn arguments(&mut self, arguments: &[String]) {
        let mut items = arguments.iter();
        while let Some(argument) = items.next() {
            match argument.as_str() {
                "--files" => {
                    let listed = items
                        .next()
                        .and_then(|list| std::fs::read_to_string(list).ok())
                        .unwrap_or_default();
                    for file in listed.lines().filter(|line| !line.is_empty()).map(PathBuf::from) {
                        let above = file.ancestors().skip(1);
                        self.listed.extend(
                            above
                                .take_while(|folder| !self.listed.contains(*folder))
                                .map(Path::to_path_buf)
                                .collect::<Vec<_>>(),
                        );
                        self.source(file);
                    }
                }
                "--classpath" | "--module-path" | "--spotbugs-classpath" => {
                    for entry in args::path_list(items.next().cloned().unwrap_or_default()) {
                        self.entry(&entry);
                    }
                }
                flag if FOLDER_VALUES.contains(&flag) => {
                    items.next();
                }
                folder if !folder.starts_with('-') && Path::new(folder).is_dir() => {
                    self.folders.insert(PathBuf::from(folder));
                }
                _ => {}
            }
        }
    }

    /// The estimate, after the source folders no `--files` list covers are read.
    fn total(mut self) -> Estimate {
        for folder in std::mem::take(&mut self.folders) {
            if !self.listed.contains(&folder) {
                self.folder(&folder);
            }
        }
        self.estimate
    }

    fn source(&mut self, file: PathBuf) {
        if !self.sources.contains(&file)
            && let Ok(metadata) = std::fs::metadata(&file)
        {
            self.estimate.source_bytes += metadata.len();
            self.sources.insert(file);
        }
    }

    fn folder(&mut self, folder: &Path) {
        let mut pending = vec![folder.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let kind = entry.file_type();
                if kind.as_ref().is_ok_and(std::fs::FileType::is_dir)
                    || (kind.is_ok_and(|kind| kind.is_symlink()) && path.is_dir())
                {
                    pending.push(path);
                } else if path.extension().is_some_and(|extension| extension == "java") {
                    self.source(path);
                }
            }
        }
    }

    fn entry(&mut self, entry: &Path) {
        let canonical = entries::canonical(entry);
        if self.estimate.entries.insert(canonical) {
            self.estimate.classpath_bytes +=
                std::fs::metadata(entry).map_or(0, |metadata| if metadata.is_file() { metadata.len() } else { 0 });
        }
    }
}

#[cfg(test)]
#[path = "unit_tests.rs"]
mod tests;
