use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const ARCHIVES: [&str; 2] = ["jar", "zip"];

fn file_digest(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..read]);
    }
}

fn entries_digest(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).ok()?;
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).ok()?;
        entries.push((entry.name().ok()?.into_owned(), entry.size(), entry.crc32()));
    }
    entries.sort();
    let text = serde_json::to_vec(&entries).ok()?;
    Some(format!("{:x}", Sha256::digest(text)))
}

fn one_file(path: &Path) -> io::Result<String> {
    let archive = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| ARCHIVES.contains(&extension));
    match archive.then(|| entries_digest(path)).flatten() {
        Some(digest) => Ok(format!("archive:{digest}")),
        None => Ok(format!("file:{}", file_digest(path)?)),
    }
}

fn folder_digest(folder: &Path) -> io::Result<String> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in walkdir::WalkDir::new(folder).follow_links(true).sort_by_file_name() {
        let entry = entry?;
        if entry.file_type().is_file() {
            files.push(entry.into_path());
        }
    }
    let mut listed = Vec::with_capacity(files.len());
    for file in files {
        let digest = one_file(&file)?;
        listed.push((
            file.strip_prefix(folder)
                .unwrap_or(&file)
                .to_string_lossy()
                .into_owned(),
            digest,
        ));
    }
    let text = serde_json::to_vec(&listed)?;
    Ok(format!("folder:{:x}", Sha256::digest(text)))
}

pub fn digest(path: &Path) -> io::Result<String> {
    match std::fs::metadata(path) {
        Ok(found) if found.is_dir() => folder_digest(path),
        Ok(found) if found.is_file() => one_file(path),
        Ok(_) => Err(io::Error::other("neither a file nor a folder")),
        Err(problem) if problem.kind() == io::ErrorKind::NotFound => Ok("absent".to_owned()),
        Err(problem) => Err(problem),
    }
}
