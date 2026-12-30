//! `typescript-import-scan --files <list> [--out <file>]`: for each listed file, the module names the structure
//! analyzer's sibling scan reads from it, as Node reads them: the `importedFiles` of the compiler's
//! `preProcessFile(text, true, true)` followed by the prefixes of template-literal `import(` and `require(` calls,
//! and whether the file re-exports. One JSON line per file: `{file, size, mtime, imports, reexports}`, where `size`
//! and `mtime` (nanoseconds, as a string) are the file's stamp when it was read; `{file, missing: true}` for a file
//! that does not exist and `{file, unread}` with the reason for one that cannot be read or scanned here, which the
//! caller scans itself.
pub mod identifiers;
mod literals;
mod patterns;
mod preprocess;
pub mod scanner;

use rayon::prelude::*;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::{Instant, UNIX_EPOCH};

pub struct Scanned {
    pub imports: Vec<String>,
    pub reexports: bool,
}

/// The scan of one file's text, decoded as Node's `readFileSync(file, 'utf8')` decodes it, or `None` when a module
/// name holds a lone surrogate (cooked from an escape), which JSON written here cannot carry as Node keeps it.
pub fn scanned(text: &str) -> Option<Scanned> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let names = preprocess::imported_files(&units)
        .into_iter()
        .chain(patterns::template_prefixes(&units));
    let imports = names
        .map(|name| String::from_utf16(&name).ok())
        .collect::<Option<Vec<String>>>()?;
    Some(Scanned {
        imports,
        reexports: patterns::reexports(&units),
    })
}

fn line(path: &str, display: &str) -> Value {
    let read = std::fs::File::open(path).and_then(|mut file| {
        let metadata = file.metadata()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok((metadata, bytes))
    });
    match read {
        Ok((metadata, bytes)) => {
            let Some(scan) = scanned(&crate::engine::encoding::typescript_lossy(&bytes)) else {
                return json!({"file": display, "unread": "a module name holds a lone surrogate"});
            };
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
            json!({
                "file": display,
                "size": metadata.len(),
                "mtime": mtime.map(|time| time.as_nanos().to_string()),
                "imports": scan.imports,
                "reexports": scan.reexports,
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({"file": display, "missing": true}),
        Err(error) => json!({"file": display, "unread": error.to_string()}),
    }
}

pub fn run(args: &[String]) {
    let started = Instant::now();
    let (files, out) = crate::cli::typescript::listed_files("typescript-import-scan", args);
    let lines: Vec<String> = files
        .par_iter()
        .map(|(path, display)| line(path, display).to_string())
        .collect();
    let mut sink = crate::cli::args::sink(out.as_deref());
    for text in &lines {
        writeln!(sink, "{text}").expect("write");
    }
    drop(sink);
    eprintln!("{} files; {:.0} ms", files.len(), started.elapsed().as_secs_f64() * 1e3);
}
