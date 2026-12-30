//! The modules each file names, as dependency-cruiser extracts them before it resolves them: what the TypeScript
//! parser finds, and which of those survive the transpile to JavaScript, which marks the rest pre-compilation only.
mod directives;
mod extract;
mod factories;
pub mod gather;
mod kept;
pub mod resolve;
mod transpile;

pub use transpile::Transpile;

use crate::typescript::resolve::side::is_typescript;

/// The modules a parsed file names, each with the kind of its statement.
pub(crate) fn listed(parsed: &crate::typescript::ParsedFile) -> Result<Vec<(String, &'static str)>, String> {
    extract::dependencies(parsed)
}

/// What a file names: each dependency with the kind of its statement, and the names, each with whether an `import()`
/// has it, that are left in the JavaScript the file compiles to.
pub struct FileImports {
    pub dependencies: Vec<(String, &'static str)>,
    pub kept: Vec<(String, bool)>,
}

/// Whether the transpile step of dependency-cruiser rewrites the file: TypeScript sources go through the compiler,
/// JavaScript sources are read as they are.
fn is_transpiled(path: &str) -> bool {
    is_typescript(path)
}

/// What the file at `path` names, or why dependency-cruiser has to read it.
pub fn of_file(path: &str, transpile: &Transpile) -> Result<FileImports, String> {
    let text = crate::engine::encoding::read_typescript(path).map_err(|error| error.to_string())?;
    let (dependencies, kept) = super::with_parsed(path, &text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return Err(parsed.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        let dependencies = extract::dependencies(parsed)?;
        let kept = match (is_transpiled(path), as_tsx(path, transpile)) {
            (false, _) => Some(kept::read_as_is(parsed)?),
            (true, false) => Some(kept::transpiled(parsed, transpile, path)?),
            (true, true) => None,
        };
        Ok((dependencies, kept))
    })?;
    match kept {
        Some(kept) => Ok(FileImports { dependencies, kept }),
        None => super::with_parsed_tsx(path, &text, |parsed| {
            if parsed.panicked || !parsed.errors.is_empty() {
                return Err(format!(
                    "read as TSX: {}",
                    parsed.errors.first().map_or("unparsed", String::as_str)
                ));
            }
            let kept = kept::transpiled(parsed, transpile, path)?;
            Ok(FileImports { dependencies, kept })
        }),
    }
}

/// Whether the transpile reads a TypeScript source as TSX while its own extension says TS: dependency-cruiser names
/// the compiler input `.tsx` whenever the tsconfig sets `jsx`.
fn as_tsx(path: &str, transpile: &transpile::Transpile) -> bool {
    transpile.tsx && !path.to_ascii_lowercase().ends_with(".tsx")
}
