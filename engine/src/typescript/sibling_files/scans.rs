//! The import scans of the sibling files, shared with the rest of the run through the scans folder: a recorded scan
//! is used while the file's size and modification time are unchanged, the others are scanned here and recorded.
use crate::typescript::import_scan::{Scanned, scanned};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

const PART: &str = ".jsonl";

struct Stamp {
    size: u64,
    mtime: String,
}

struct Recorded {
    size: u64,
    mtime: Option<String>,
    scan: Arc<Scanned>,
}

/// A recorded line as this scan and Node's write it.
#[derive(Deserialize)]
struct Line<'l> {
    #[serde(borrow)]
    file: Cow<'l, str>,
    size: u64,
    #[serde(borrow)]
    mtime: Cow<'l, str>,
    #[serde(borrow)]
    imports: Vec<Name<'l>>,
    reexports: bool,
}

#[derive(Deserialize)]
struct Name<'l>(#[serde(borrow)] Cow<'l, str>);

fn stamp_of(metadata: &std::fs::Metadata) -> Option<Stamp> {
    let mtime = metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos()
        .to_string();
    Some(Stamp {
        size: metadata.len(),
        mtime,
    })
}

fn recorded_of(value: &Value) -> Option<(String, Recorded)> {
    let file = value.get("file")?.as_str()?.to_string();
    let size = value.get("size")?.as_u64()?;
    let imports = value.get("imports")?.as_array()?;
    let imports = imports
        .iter()
        .filter_map(|name| name.as_str().map(String::from))
        .collect();
    let mtime = value.get("mtime").and_then(Value::as_str).map(String::from);
    let reexports = value.get("reexports") == Some(&Value::Bool(true));
    Some((
        file,
        Recorded {
            size,
            mtime,
            scan: Arc::new(Scanned { imports, reexports }),
        },
    ))
}

fn recorded_line(line: &str) -> Option<(String, Recorded)> {
    let written_here = line.starts_with('{').then(|| serde_json::from_str::<Line>(line));
    let Some(Ok(found)) = written_here else {
        return serde_json::from_str::<Value>(line).ok().as_ref().and_then(recorded_of);
    };
    let imports = found.imports.into_iter().map(|name| name.0.into_owned()).collect();
    let recorded = Recorded {
        size: found.size,
        mtime: Some(found.mtime.into_owned()),
        scan: Arc::new(Scanned {
            imports,
            reexports: found.reexports,
        }),
    };
    Some((found.file.into_owned(), recorded))
}

fn recorded_scans(folder: &Path) -> FxHashMap<String, Recorded> {
    let mut known = FxHashMap::default();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return known;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().ends_with(PART) {
            continue;
        }
        let Ok(text) = crate::engine::encoding::read_typescript(entry.path()) else {
            continue;
        };
        for line in text.lines().filter(|line| !line.is_empty()) {
            if let Some((file, recorded)) = recorded_line(line) {
                known.insert(file, recorded);
            }
        }
    }
    known
}

enum Fresh {
    Missing,
    Scanned(Stamp, Scanned),
    Unread(String),
}

fn fresh_scan(file: &str) -> Fresh {
    let read = std::fs::File::open(file).and_then(|mut opened| {
        let metadata = opened.metadata()?;
        let mut bytes = Vec::new();
        opened.read_to_end(&mut bytes)?;
        Ok((metadata, bytes))
    });
    match read {
        Ok((metadata, bytes)) => match (
            stamp_of(&metadata),
            scanned(&crate::engine::encoding::typescript_lossy(&bytes)),
        ) {
            (Some(stamp), Some(scan)) => Fresh::Scanned(stamp, scan),
            (None, _) => Fresh::Unread(format!("{file} has no modification time")),
            (_, None) => Fresh::Unread(format!("a module name in {file} holds a lone surrogate")),
        },
        Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => Fresh::Missing,
        Err(problem) => Fresh::Unread(format!("cannot read {file}: {problem}")),
    }
}

fn record(folder: &Path, fresh: &[(&String, Stamp, Arc<Scanned>)]) {
    if fresh.is_empty() || std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(|time| time.as_nanos());
    let name = format!("engine-{}-{stamp}", std::process::id());
    let lines: String = fresh
        .iter()
        .map(|(file, stamp, scan)| {
            let line = json!({"file": file, "size": stamp.size, "mtime": stamp.mtime, "imports": scan.imports, "reexports": scan.reexports});
            format!("{line}\n")
        })
        .collect();
    let part = folder.join(format!("{name}.part"));
    if std::fs::write(&part, lines).is_ok() {
        let _ = std::fs::rename(&part, folder.join(format!("{name}{PART}")));
    }
}

enum Known {
    Missing,
    Stale,
    Current(Arc<Scanned>),
}

/// Each file's scan, none for one that does not exist; an error names a file only Node can scan.
pub fn scans_of(files: &[String], folder: Option<&Path>) -> Result<Vec<Option<Arc<Scanned>>>, String> {
    let known = folder.map_or_default(recorded_scans);
    let current = |file: &String, stamp: &Stamp| {
        known
            .get(file)
            .filter(|it| it.size == stamp.size && it.mtime.as_deref() == Some(stamp.mtime.as_str()))
            .map(|it| it.scan.clone())
    };
    let mut scans: Vec<Known> = files
        .par_iter()
        .map(|file| {
            std::fs::metadata(file).map_or(Known::Missing, |metadata| {
                let scan = stamp_of(&metadata).and_then(|stamp| current(file, &stamp));
                scan.map_or(Known::Stale, Known::Current)
            })
        })
        .collect();
    let stale: Vec<usize> = (0..files.len())
        .filter(|at| matches!(scans[*at], Known::Stale))
        .collect();
    let fresh: Vec<(usize, Fresh)> = stale.par_iter().map(|at| (*at, fresh_scan(&files[*at]))).collect();
    let mut recorded = Vec::new();
    for (at, outcome) in fresh {
        match outcome {
            Fresh::Missing => {}
            Fresh::Unread(reason) => return Err(reason),
            Fresh::Scanned(stamp, scan) => {
                let scan = Arc::new(scan);
                scans[at] = Known::Current(scan.clone());
                recorded.push((&files[at], stamp, scan));
            }
        }
    }
    if let Some(folder) = folder {
        record(folder, &recorded);
    }
    let found = scans.into_iter().map(|scan| match scan {
        Known::Current(scan) => Some(scan),
        Known::Missing | Known::Stale => None,
    });
    Ok(found.collect())
}
