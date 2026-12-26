//! The files that sequelize-cli loads because `.sequelizerc` names their folder.
use super::paths::module::{Module, key_name};
use super::paths::text::{Tail, Text};
use super::paths::value::Reader;
use crate::typescript::knip::files::paths;
use crate::typescript::resolve::with_side_parsed;
use oxc_ast::AstKind;
use std::path::Path;

pub const FILE: &str = ".sequelizerc";
const FOLDERS: [&str; 3] = ["migrations-path", "seeders-path", "models-path"];
const CONFIG: &str = "config";

/// The absolute starts of what is loaded, and how a path goes on from there.
pub fn loaded(root: &Path) -> Vec<(String, Tail)> {
    let file = root.join(FILE);
    let Some(text) = crate::engine::source::read_text(&file) else {
        return Vec::new();
    };
    let text = if text.trim_start().starts_with('{') {
        format!("({text})")
    } else {
        text
    };
    let script = format!("{}.js", file.to_string_lossy());
    let found = with_side_parsed(&script, &text, |parsed| {
        let module = Module::of(parsed, &file);
        let reader = Reader::of(&module, root);
        let mut found = Vec::new();
        for node in module.semantic.nodes().iter() {
            let AstKind::ObjectProperty(property) = node.kind() else {
                continue;
            };
            let Some(name) = key_name(&property.key) else {
                continue;
            };
            let is_folder = FOLDERS.contains(&name.as_str());
            if !is_folder && name != CONFIG {
                continue;
            }
            for text in reader
                .texts(&property.value)
                .into_iter()
                .filter(|text| text.tail == Tail::None)
            {
                let whole = Text::process_folder(root).joined(text, true).fixed;
                let whole = paths::normalize(&whole).trim_end_matches('/').to_string();
                found.push(if is_folder {
                    (format!("{whole}/"), Tail::Name)
                } else {
                    (whole, Tail::None)
                });
            }
        }
        found
    });
    found.unwrap_or_default()
}
