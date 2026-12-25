//! Which compiler binaries the engine may talk to. The API server is not a stable interface: the node table
//! layout and the numbers in `tables.rs` belong to one compiler version, so only listed versions are used.
use super::tables::GENERATED_FROM;
use std::path::Path;
use std::process::Command;

/// Compiler versions whose API server the engine was checked against.
pub const SUPPORTED: &[&str] = &[GENERATED_FROM];

/// The version a compiler binary reports, when it is one the engine supports.
pub fn supported_version(executable: &Path) -> Result<String, String> {
    let output = Command::new(executable)
        .arg("--version")
        .output()
        .map_err(|error| format!("cannot start the TypeScript compiler {}: {error}", executable.display()))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let version = version_in(&text).ok_or_else(|| format!("{} did not report a version", executable.display()))?;
    if SUPPORTED.contains(&version) {
        Ok(version.to_string())
    } else {
        Err(format!(
            "TypeScript {version} is not supported by this engine (supported: {})",
            SUPPORTED.join(", ")
        ))
    }
}

/// The TypeScript version a `--version` line names. tsrs prints the TypeScript version it pins first, then
/// its own release in brackets ("Version 7.1.1-rc (tsrs 7.1.0-rc.3, ...)"), and answers like that version.
fn version_in(text: &str) -> Option<&str> {
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Version "))?
        .trim();
    match line.split_once(" (") {
        Some((version, port)) if port.starts_with("tsrs ") && port.ends_with(')') => Some(version.trim()),
        Some(_) => None,
        None => Some(line),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_line() {
        assert_eq!(version_in("Version 7.0.2\n"), Some("7.0.2"));
        assert_eq!(version_in("tsc: error"), None);
    }

    #[test]
    fn reads_the_typescript_version_tsrs_pins() {
        let tsrs = "Version 7.1.1-rc (tsrs 7.1.0-rc.3, microsoft/TypeScript@752806420946)\n";
        assert_eq!(version_in(tsrs), Some("7.1.1-rc"));
        assert_eq!(version_in("Version 7.1.1-rc (other 1.0)\n"), None);
        assert_eq!(version_in("Version 7.1.1-rc (tsrs 7.1.0-rc.3\n"), None);
    }

    #[test]
    fn a_missing_binary_is_reported_not_fatal() {
        let error = supported_version(Path::new("/nonexistent/tsc")).unwrap_err();
        assert!(error.starts_with("cannot start the TypeScript compiler"));
    }
}
