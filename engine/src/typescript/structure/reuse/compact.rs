//! Definitions as `typescript-reuse --compact` writes them. A big project has millions of tokens, and the reader
//! parses each one: they go out as one string, and what a definition reads of its own file as part of one digest.
use super::definitions::{Binding, Definition, hash};
use crate::typescript::strings::Halves;
use serde::Serialize;

/// Between two tokens of `code`. JSON writes it as one byte, and no source is expected to hold it.
const SEPARATOR: &str = "\u{7f}";

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    pub name: String,
    pub specifier: String,
    pub imported: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Compact {
    pub name: String,
    pub kind: &'static str,
    /// The tokens joined by U+007F; `tokens` instead when one holds that character, or when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<Vec<String>>,
    /// Of the text, and of each name it reads from its file with what that name means when the file itself says so.
    pub digest: String,
    /// The names it reads that the file imports: what they mean depends on where the specifier leads.
    pub imports: Vec<Import>,
    pub size: usize,
    pub exported: bool,
    pub is_default: bool,
    pub literal: bool,
    pub component: bool,
    pub line: u32,
    pub lines: u32,
    pub used_locally: bool,
}

impl Compact {
    pub fn of(halves: Halves, definition: Definition) -> Self {
        let mut digested = definition.text;
        digested.push('|');
        let mut imports = Vec::new();
        for (index, free) in definition.free.into_iter().enumerate() {
            if index > 0 {
                digested.push(',');
            }
            digested.push_str(&free.name);
            digested.push('=');
            match free.binding {
                Binding::Local { text } => digested.push_str(&text),
                Binding::Import { specifier, imported } => imports.push(Import {
                    name: free.name,
                    specifier,
                    imported,
                }),
            }
        }
        let tokens = definition.tokens;
        let joins = !tokens.is_empty() && !tokens.iter().any(|token| token.contains(SEPARATOR));
        Self {
            code: joins.then(|| tokens.join(SEPARATOR)),
            tokens: (!joins).then_some(tokens),
            digest: hash(halves, &digested),
            imports,
            name: definition.name,
            kind: definition.kind,
            size: definition.size,
            exported: definition.exported,
            is_default: definition.is_default,
            literal: definition.literal,
            component: definition.component,
            line: definition.line,
            lines: definition.lines,
            used_locally: definition.used_locally,
        }
    }
}
