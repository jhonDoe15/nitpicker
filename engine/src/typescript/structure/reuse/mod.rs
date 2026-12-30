//! Facts for the duplicate and reuse rules: what each file defines, imports and exports, and its functions as
//! units for the near-duplicate rules.
pub mod definitions;
pub mod modules;
pub mod parts;
pub mod references;
pub mod trees;
pub mod units;
pub mod untyped;

use crate::engine::report;
use crate::typescript::tokens::TokenTexts;
use crate::typescript::tree::Tree;
use crate::typescript::{ParsedFile, with_tokens};
use definitions::Definition;
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileFacts {
    pub path: String,
    /// Set when the engine cannot read the file the way the compiler does; the file is then handed back.
    #[serde(skip)]
    pub unparsed: Option<String>,
    pub definitions: Vec<Definition>,
    pub imports: Vec<modules::Import>,
    pub dynamic_imports: Vec<String>,
    pub exports: modules::Exports,
    pub jsx_tags: Vec<String>,
    pub near_duplicate_units: Vec<crate::near::units::Unit>,
}

/// Everything but the definitions: `definitions_of` reads those from a file parsed with its tokens kept.
pub fn file_facts(file: &ParsedFile, display: &str) -> FileFacts {
    if !file.has_tree {
        return FileFacts {
            path: display.to_string(),
            unparsed: Some(file.errors.join("; ")),
            ..FileFacts::default()
        };
    }
    let tree = Tree::of(file.program);
    let imports = modules::imports(file);
    let mut imported = std::collections::HashMap::new();
    for import in &imports {
        let entries = import
            .default_name
            .iter()
            .map(|local| (local, "default"))
            .chain(import.namespace_name.iter().map(|local| (local, "*")))
            .chain(import.named.iter().map(|named| (&named.local, named.imported.as_str())));
        for (local, name) in entries {
            imported.insert(local.clone(), format!("{}#{name}", import.specifier));
        }
    }
    FileFacts {
        path: display.to_string(),
        unparsed: None,
        definitions: Vec::new(),
        near_duplicate_units: units::units(file, &tree, display, &imported),
        imports,
        dynamic_imports: modules::dynamic_imports(file.halves, &tree),
        exports: modules::exports(file),
        jsx_tags: modules::jsx_tags(file, &tree),
    }
}

/// Whether the definitions of a file are compared with those of another tree, which reads their code without its types.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Alone,
    Compared,
}

/// The top-level definitions of a file that was parsed with its tokens kept.
pub fn definitions_of(file: &ParsedFile, tree: &Tree, form: Form) -> Vec<Definition> {
    let texts = TokenTexts::of(file, tree);
    let names = references::Names::of(tree);
    let type_only = (form == Form::Compared).then(|| untyped::TypeOnly::of(file, tree));
    let reader = definitions::Reader {
        file,
        texts: &texts,
        names: &names,
        type_only: type_only.as_ref(),
    };
    reader.definitions()
}

/// Writes one JSON line per file, in the order listed: its facts, or a hand-back when the engine cannot read it.
/// `files` pairs the path to read with the path to report. Files are read in batches so the text of all facts is never
/// held at once.
pub fn write_facts(files: &[(String, String)], out: &mut dyn std::io::Write) -> std::io::Result<()> {
    for batch in files.chunks(256) {
        let lines: Vec<String> = batch
            .par_iter()
            .map(|(path, display)| {
                let line = || {
                    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                    let text = String::from_utf8_lossy(&bytes);
                    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                    with_tokens(path, text, |file| {
                        let mut facts = file_facts(file, display);
                        if let Some(reason) = facts.unparsed.take() {
                            return Err(reason);
                        }
                        facts.definitions = definitions_of(file, &Tree::of(file.program), Form::Compared);
                        Ok(file.halves.json(serde_json::to_string(&facts).expect("json")))
                    })
                };
                crate::engine::guard::file("typescript-reuse", display, line)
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
