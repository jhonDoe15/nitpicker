//! `java-module` requests as the units of a build session: `<id>.java-module.json` in the inbox holds what a
//! `java-module` request file holds. The estimate counts each source file the families name once, the way the shared
//! visit reads it once (`--files` lists and source folders given as they are), and the class path entries they name;
//! a class folder counts no bytes. The flags read here are those `cli::java::call_argument` reads paths from.
use crate::cli::args;
use crate::engine::session::{Estimate, Served, Units};
use crate::java::types::index::entries;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const SUFFIX: &str = "java-module.json";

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
        let Ok(text) = std::fs::read_to_string(request) else { return Estimate::default() };
        let Ok(module) = super::request::read(&text) else { return Estimate::default() };
        let mut counted = Counted::default();
        for family in &module.families {
            counted.arguments(&family.arguments);
        }
        counted.estimate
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
}

impl Counted {
    fn arguments(&mut self, arguments: &[String]) {
        let mut items = arguments.iter();
        while let Some(argument) = items.next() {
            match argument.as_str() {
                "--files" => {
                    let listed = items.next().and_then(|list| std::fs::read_to_string(list).ok()).unwrap_or_default();
                    listed.lines().filter(|line| !line.is_empty()).for_each(|file| self.source(PathBuf::from(file)));
                }
                "--classpath" | "--module-path" | "--spotbugs-classpath" => {
                    for entry in args::path_list(items.next().cloned().unwrap_or_default()) {
                        self.entry(&entry);
                    }
                }
                folder if !folder.starts_with('-') && Path::new(folder).is_dir() => self.folder(Path::new(folder)),
                _ => {}
            }
        }
    }

    fn source(&mut self, file: PathBuf) {
        if let Ok(metadata) = std::fs::metadata(&file)
            && self.sources.insert(file)
        {
            self.estimate.source_bytes += metadata.len();
        }
    }

    fn folder(&mut self, folder: &Path) {
        let mut pending = vec![folder.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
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
            self.estimate.classpath_bytes += std::fs::metadata(entry).map_or(0, |metadata| if metadata.is_file() { metadata.len() } else { 0 });
        }
    }
}
