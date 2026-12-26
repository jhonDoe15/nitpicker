//! `typedProgramRule` and `isProjectSource`: rules that learn a convention from every source file of the
//! compiler's program and report the linted file's departures from it. Both the index and the findings are read
//! from the compiler's trees, as the plugin rules read them, and the index is built once for the run.
pub mod nodes;

use crate::typescript::rules::Context;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::ROOT;
use regex::Regex;
use std::rc::Rc;

const CODE: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// `isProjectSource`: a file of the program that is not a declaration file, not under `node_modules` and whose
/// whole path does not match the rule's test pattern. Files the engine cannot walk (JSON modules) hold no code.
pub fn project_sources(types: &mut Types, tests: &Regex) -> Vec<String> {
    types
        .program_files()
        .into_iter()
        .filter(|file| {
            let name = file.replace('\\', "/");
            !is_declaration_file(&name)
                && !name.contains("/node_modules/")
                && !tests.is_match(&name)
                && CODE.iter().any(|extension| name.ends_with(extension))
        })
        .collect()
}

/// The root of the compiler's tree of a file.
pub fn root_of(types: &mut Types, path: &str) -> Option<At> {
    let table = types.table_of(path)?;
    Some(At {
        table,
        path: Rc::from(path),
        index: ROOT,
    })
}

/// Walks the tree of each file, then forgets the tables the session did not hold before.
pub fn each_file(types: &mut Types, files: &[String], mut visit: impl FnMut(&mut Types, At)) {
    for file in files {
        let kept = types.session.has_table(file) || file == types.file();
        let Some(root) = root_of(types, file) else { return };
        visit(types, root);
        if !kept {
            types.session.release_table(file);
        }
        if types.refused.is_some() {
            return;
        }
    }
}

/// The byte offset in the engine's text of a place the compiler counts in UTF-16 units after the byte order mark.
fn byte_offset(text: &str, unit: u32) -> u32 {
    let mark = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let mut counted = 0;
    for (at, character) in text[mark..].char_indices() {
        if counted >= unit {
            return (mark + at) as u32;
        }
        counted += character.len_utf16() as u32;
    }
    text.len() as u32
}

/// Reports a node of the linted file's compiler tree, from its first token to its end, as `typedProgramRule` does.
pub fn report_node(context: &mut Context, rule: &str, node: &At, message: String) {
    let text = context.file.text;
    let start = byte_offset(text, node.table.start(node.index));
    let end = byte_offset(text, node.table.end(node.index));
    context.report_range(rule, start, Some(end), message);
}

/// `Math.round(part / whole * 100)`.
pub fn percent(part: usize, whole: usize) -> u32 {
    let share = part as f64 / whole as f64 * 100.0;
    (share + 0.5).floor() as u32
}

#[cfg(test)]
mod tests {
    use super::{byte_offset, percent};

    #[test]
    fn counts_units_after_the_mark() {
        assert_eq!(byte_offset("\u{feff}a😀b", 0), 3);
        assert_eq!(byte_offset("\u{feff}a😀b", 3), 8);
        assert_eq!(byte_offset("ab", 9), 2);
    }

    #[test]
    fn rounds_halves_up() {
        assert_eq!(percent(7, 8), 88);
        assert_eq!(percent(1, 8), 13);
        assert_eq!(percent(2, 3), 67);
    }
}
