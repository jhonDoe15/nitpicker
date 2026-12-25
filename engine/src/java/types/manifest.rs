//! The `Class-Path` attribute of a class path jar's manifest, read as javac reads it (`FSInfo.getJarClassPath`): the
//! main section's value split on white space, each part a URL relative to the jar's own location. javac adds only the
//! parts that are files which exist, so a jar whose parts are all missing names no more entries. When the main section
//! repeats the attribute, the last one counts; every one is looked at here, which can only add hand-backs.
use std::path::{Component, Path, PathBuf};

/// The main section's attributes: names and values, continuation lines joined.
fn main_attributes(text: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in text.split("\r\n").flat_map(|line| line.split(['\r', '\n'])) {
        if line.is_empty() {
            break;
        }
        match (line.strip_prefix(' '), found.last_mut()) {
            (Some(more), Some((_, value))) => value.push_str(more),
            _ => {
                let (name, value) = line.split_once(':').unwrap_or((line, ""));
                found.push((name.to_string(), value.strip_prefix(' ').unwrap_or(value).to_string()));
            }
        }
    }
    found
}

/// A part resolved against the jar's folder as a relative URL resolves: `.` and `..` folded without reading the file
/// system. `None` for a part the engine does not resolve as javac would: a scheme, an escape, a query or a fragment.
fn resolved(folder: &Path, part: &str) -> Option<PathBuf> {
    if part.contains([':', '%', '?', '#', '\\']) {
        return None;
    }
    let joined = if part.starts_with('/') {
        PathBuf::from(part)
    } else {
        folder.join(part)
    };
    let mut folded = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other),
        }
    }
    Some(folded)
}

/// Whether javac adds an entry to the class path from the manifest of the jar at `jar`.
pub fn names_more_entries(jar: &Path, manifest: &[u8]) -> bool {
    let text = String::from_utf8_lossy(manifest);
    let folder = std::path::absolute(jar)
        .ok()
        .and_then(|jar| jar.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    main_attributes(&text)
        .into_iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("Class-Path"))
        .any(|(_, value)| {
            value
                .split_whitespace()
                .any(|part| resolved(&folder, part).is_none_or(|path| path.exists()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(case: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("manifest-paths-{}-{case}", std::process::id()));
        std::fs::create_dir_all(folder.join("lib")).unwrap();
        std::fs::write(folder.join("lib/present.jar"), b"").unwrap();
        folder
    }

    #[test]
    fn missing_parts_name_nothing() {
        let jar = folder("missing").join("main.jar");
        assert!(!names_more_entries(
            &jar,
            b"Manifest-Version: 1.0\r\nClass-Path: absent.jar lib/also-absent.jar\r\n"
        ));
        assert!(!names_more_entries(
            &jar,
            b"Manifest-Version: 1.0\nBoot-Class-Path: lib/present.jar\n"
        ));
        assert!(!names_more_entries(
            &jar,
            b"Manifest-Version: 1.0\n\nName: x\nClass-Path: lib/present.jar\n"
        ));
        assert!(!names_more_entries(&jar, b"Class-Path: \n"));
        let _ = std::fs::remove_dir_all(jar.parent().unwrap());
    }

    #[test]
    fn present_or_unreadable_parts_name_more() {
        let jar = folder("present").join("main.jar");
        assert!(names_more_entries(&jar, b"Class-Path: absent.jar lib/present.jar\n"));
        assert!(names_more_entries(&jar, b"class-path: absent.jar lib/pre\n sent.jar\n"));
        assert!(names_more_entries(&jar, b"Class-Path: other/../lib/./present.jar\n"));
        assert!(names_more_entries(&jar, b"Class-Path: lib/\n"));
        assert!(names_more_entries(&jar, b"Class-Path: file:/elsewhere.jar\n"));
        assert!(names_more_entries(&jar, b"Class-Path: a%20b.jar\n"));
        assert!(names_more_entries(
            &jar,
            b"Class-Path: absent.jar\nClass-Path: lib/present.jar\n"
        ));
        let _ = std::fs::remove_dir_all(jar.parent().unwrap());
    }
}
