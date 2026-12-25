//! The import scans of the sibling files, shared with the rest of the run through the scans folder: a recorded scan
//! is used while the file's size and modification time are unchanged, the others are scanned here and recorded.
use crate::typescript::import_scan::{Scanned, scanned};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

const PART: &str = ".jsonl";

struct Stamp {
    size: u64,
    mtime: String,
}

struct Recorded {
    size: u64,
    mtime: Option<String>,
    scan: Scanned,
}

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
            scan: Scanned { imports, reexports },
        },
    ))
}

fn recorded_scans(folder: &Path) -> HashMap<String, Recorded> {
    let mut known = HashMap::new();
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
            if let Some((file, recorded)) = serde_json::from_str::<Value>(line).ok().as_ref().and_then(recorded_of) {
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

fn record(folder: &Path, fresh: &[(&String, &Stamp, &Scanned)]) {
    if fresh.is_empty() || std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_nanos())
        .unwrap_or_default();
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

/// Each existing file's scan, by file; an error names a file only Node can scan.
pub fn scans_of(files: &[String], folder: Option<&Path>) -> Result<HashMap<String, Scanned>, String> {
    let mut known = folder.map(recorded_scans).unwrap_or_default();
    let is_current = |file: &String, stamp: &Stamp| {
        known
            .get(file)
            .is_some_and(|it| it.size == stamp.size && it.mtime.as_deref() == Some(stamp.mtime.as_str()))
    };
    let states: Vec<(&String, Option<bool>)> = files
        .par_iter()
        .map(|file| match std::fs::metadata(file) {
            Err(_) => (file, None),
            Ok(metadata) => (
                file,
                Some(stamp_of(&metadata).is_some_and(|stamp| is_current(file, &stamp))),
            ),
        })
        .collect();
    let stale: Vec<&String> = states
        .iter()
        .filter(|(_, state)| *state == Some(false))
        .map(|(file, _)| *file)
        .collect();
    let fresh: Vec<(&String, Fresh)> = stale.par_iter().map(|file| (*file, fresh_scan(file))).collect();
    let mut recorded = Vec::new();
    for (file, outcome) in &fresh {
        match outcome {
            Fresh::Missing => {}
            Fresh::Unread(reason) => return Err(reason.clone()),
            Fresh::Scanned(stamp, scan) => recorded.push((*file, stamp, scan)),
        }
    }
    if let Some(folder) = folder {
        record(folder, &recorded);
    }
    let mut scans: HashMap<String, Scanned> = HashMap::new();
    for (file, state) in &states {
        if *state == Some(true)
            && let Some(found) = known.remove(*file)
        {
            scans.insert((*file).clone(), found.scan);
        }
    }
    for (file, outcome) in fresh {
        if let Fresh::Scanned(_, scan) = outcome {
            scans.insert(file.clone(), scan);
        }
    }
    Ok(scans)
}
