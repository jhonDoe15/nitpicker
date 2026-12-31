//! `typealias` in Kotlin: one that names a type of a folder below its own file passes that type on.
use super::{Bindings, Index};
use crate::java::reuse::definitions::Definition;
use crate::java::tokens::{Kind, Token};
use crate::project::facts::{Import, Name};

/// An alias of a type in a folder below, as the import that passes it on.
pub struct Reexport {
    pub import: Import,
    /// The name other files know the type by.
    pub public_name: String,
}

fn folder_of(file: &str) -> &str {
    file.rfind('/').map_or("", |slash| &file[..=slash])
}

/// The names of a dotted path, when the tokens are only that.
fn path_names<'a>(tokens: &[Token<'a>]) -> Option<Vec<&'a str>> {
    let is_path = tokens.len() % 2 == 1
        && tokens.iter().enumerate().all(|(at, token)| {
            if at.is_multiple_of(2) {
                token.kind == Kind::Identifier
            } else {
                token.text == "."
            }
        });
    is_path.then(|| tokens.iter().step_by(2).map(|token| token.text).collect())
}

fn target_file<'e>(index: &Index<'e>, bindings: &Bindings<'e>, path: &[&'e str]) -> Option<&'e str> {
    if let [name] = path {
        let targets = bindings.targets(name);
        return targets.iter().find(|target| target.is_type).map(|target| target.file);
    }
    index.type_file(&path.join("."), bindings.entry.module)
}

fn reexport(bindings: &Bindings, definition: &Definition) -> Option<Reexport> {
    let entry = bindings.entry;
    let declaration = &entry.parsed.tokens[definition.start..definition.end];
    let keyword = declaration.iter().position(|token| token.text == "typealias")?;
    let assign = declaration.iter().position(|token| token.text == "=")?;
    let is_hidden = |token: &Token| matches!(token.text, "private" | "internal");
    if declaration[..keyword].iter().any(is_hidden) {
        return None;
    }
    let path = path_names(&declaration[assign + 1..])?;
    let to = target_file(bindings.index, bindings, &path)?;
    let folder = folder_of(entry.file);
    if !to.starts_with(folder) || folder_of(to) == folder {
        return None;
    }
    let name = *path.last()?;
    let alias = declaration.get(keyword + 1).map(|token| token.text);
    let alias = alias.filter(|alias| *alias != name);
    Some(Reexport {
        public_name: alias.unwrap_or(name).to_string(),
        import: Import {
            from: entry.file.to_string(),
            to: to.to_string(),
            names: vec![Name {
                name: name.to_string(),
                alias: alias.map(ToString::to_string),
            }],
            reexport: true,
            ..Import::default()
        },
    })
}

impl Reexport {
    /// The aliases of a file that pass a type on.
    pub fn all_of(bindings: &Bindings) -> Vec<Reexport> {
        let parsed = &bindings.entry.parsed;
        let types = parsed
            .definitions
            .iter()
            .filter(|definition| parsed.kotlin && definition.kind == "type" && definition.owner.is_none());
        types.filter_map(|definition| reexport(bindings, definition)).collect()
    }
}
