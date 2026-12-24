//! The files that sequelize-cli loads because `.sequelizerc` names their folder.
use super::paths::module::{Module, key_name};
use super::paths::text::{Tail, Text};
use super::paths::value::Reader;
use crate::typescript::EXTENSIONS;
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
    let Some(text) = crate::engine::source::read_text(&file) else { return Vec::new() };
    let text = if text.trim_start().starts_with('{') { format!("({text})") } else { text };
    let script = format!("{}.js", file.to_string_lossy());
    let found = with_side_parsed(&script, &text, |parsed| {
        let module = Module::of(parsed, &file);
        let reader = Reader { module: &module, root };
        let mut found = Vec::new();
        for node in module.semantic.nodes().iter() {
            let AstKind::ObjectProperty(property) = node.kind() else { continue };
            let Some(name) = key_name(&property.key) else { continue };
            let is_folder = FOLDERS.contains(&name.as_str());
            if !is_folder && name != CONFIG {
                continue;
            }
            for text in reader.texts(&property.value).into_iter().filter(|text| text.tail == Tail::None) {
                let whole = Text::process_folder(root).joined(text, true).fixed;
                let whole = paths::normalize(&whole).trim_end_matches('/').to_string();
                found.push(if is_folder { (format!("{whole}/"), Tail::Name) } else { (whole, Tail::None) });
            }
        }
        found
    });
    found.unwrap_or_default()
}

/// The file that a module path without a pattern stands for.
pub fn named<'n>(names: &'n [String], root: &Path, path: &str) -> Vec<&'n String> {
    let whole = root.to_string_lossy();
    let Some(path) = path.strip_prefix(whole.as_ref()).and_then(|rest| rest.strip_prefix('/')) else {
        return Vec::new();
    };
    let ends = |name: &&String| {
        name.strip_prefix(path).is_some_and(|rest| {
            rest.is_empty() || EXTENSIONS.iter().any(|end| rest == format!(".{end}") || rest == format!("/index.{end}"))
        })
    };
    names.iter().filter(ends).collect()
}
