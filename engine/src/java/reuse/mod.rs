//! The reuse facts of Java files (`java-reuse`): the near-duplicate units (each method, constructor and lambda field
//! as a language-neutral tree, in the shape the Node analyzer builds from web-tree-sitter's tree of the same file),
//! and its definitions, imports and tokens. `whole` runs the rules over the definitions and functions of a project.
mod context;
mod definitions;
mod expressions;
mod links;
mod names;
mod nodes;
mod statements;
#[cfg(test)]
mod tests;
mod units;
pub mod ahead;
pub mod whole;

use crate::engine::report;
use crate::near::units::Unit;
use definitions::written::Written;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileFacts<'f> {
    path: &'f str,
    near_duplicate_units: Vec<Unit>,
    #[serde(flatten)]
    definitions: Written<'f, 'f>,
}

/// The units of Java source text, parsed as written: the TypeScript side parses the raw text too, so the lines and
/// the snippets of both agree.
pub fn parse_units(text: &str, display: &str) -> Result<Vec<Unit>, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|problem| problem.to_string())?;
    let tree = parser.parse(text, None).ok_or("the parser gave no tree")?;
    if !crate::engine::guard::within_limit(&tree) {
        return Err(crate::engine::guard::TOO_DEEP.to_string());
    }
    Ok(units::java_units(text, tree.root_node(), display))
}

/// Writes one JSON line per file, in the order listed: its units, or a hand-back when the engine cannot read it.
/// `files` pairs the path to read with the path to report. Files are read in batches so the text of all facts is
/// never held at once.
pub fn write_facts(files: &[(String, String)], out: &mut dyn std::io::Write) -> std::io::Result<()> {
    for batch in files.chunks(256) {
        let lines: Vec<String> = batch
            .par_iter()
            .map(|(path, display)| {
                let line = || {
                    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                    let text = String::from_utf8_lossy(&bytes);
                    let near_duplicate_units = parse_units(&text, display)?;
                    let read = definitions::read(&text, false);
                    let facts = FileFacts {
                        path: display,
                        near_duplicate_units,
                        definitions: Written::from(&read),
                    };
                    Ok::<String, String>(serde_json::to_string(&facts).expect("json"))
                };
                crate::engine::guard::file("java-reuse", display, line)
                    .and_then(|line| line)
                    .unwrap_or_else(|reason| {
                        report::fact_hand_back_line(display, report::Reason::Unparsed, Some(&reason)).to_string()
                    })
            })
            .collect();
        for line in lines {
            out.write_all(line.as_bytes())?;
            out.write_all(b"\n")?;
        }
    }
    out.flush()
}
