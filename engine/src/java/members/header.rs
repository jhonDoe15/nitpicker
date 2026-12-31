//! The package and the imports of a file.
use super::Layout;
use crate::java::tokens::{Kind, Token};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ImportEntry {
    pub path: String,
    pub wildcard: bool,
    #[serde(rename = "static")]
    pub is_static: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

/// The package name, the imports and the index of the first token after them.
pub struct Header {
    pub package_name: String,
    pub imports: Vec<ImportEntry>,
    pub end: usize,
}

fn is_name_part(token: Option<&Token>) -> bool {
    token.is_some_and(|token| token.kind == Kind::Identifier || token.text == "*")
}

fn dotted_name(layout: &Layout, index: usize) -> (Vec<String>, usize) {
    let tokens = layout.tokens;
    let mut parts = Vec::new();
    let mut position = index;
    while is_name_part(tokens.get(position)) {
        parts.push(layout.text(position).to_string());
        if layout.text(position + 1) != "." {
            break;
        }
        position += 2;
    }
    let end = if is_name_part(tokens.get(position)) {
        position + 1
    } else {
        index.max(position.saturating_sub(1))
    };
    (parts, end)
}

fn import_at(layout: &Layout, index: usize) -> (ImportEntry, usize) {
    let is_static = layout.text(index + 1) == "static";
    let (mut parts, end) = dotted_name(layout, index + if is_static { 2 } else { 1 });
    let wildcard = parts.last().is_some_and(|part| part == "*");
    if wildcard {
        parts.pop();
    }
    let aliased = layout.text(end) == "as"
        && layout
            .tokens
            .get(end + 1)
            .is_some_and(|token| token.kind == Kind::Identifier);
    let alias = aliased.then(|| layout.text(end + 1).to_string());
    (
        ImportEntry {
            path: parts.join("."),
            wildcard,
            is_static,
            alias,
        },
        if aliased { end + 2 } else { end },
    )
}

/// `import module java.base;`, which brings in no type by name.
fn imports_module(layout: &Layout, index: usize) -> bool {
    !layout.kotlin && layout.text(index + 1) == "module" && is_name_part(layout.tokens.get(index + 2))
}

pub fn read_header(layout: &Layout) -> Header {
    let mut header = Header {
        package_name: String::new(),
        imports: Vec::new(),
        end: 0,
    };
    let mut position = 0;
    loop {
        let index = layout.annotations_end(position);
        let next = match layout.text(index) {
            "package" => {
                let (parts, end) = dotted_name(layout, index + 1);
                header.package_name = parts.join(".");
                end
            }
            "import" if imports_module(layout, index) => dotted_name(layout, index + 2).1,
            "import" => {
                let (entry, end) = import_at(layout, index);
                header.imports.push(entry);
                end
            }
            ";" => index + 1,
            _ => return header,
        };
        header.end = next;
        position = next;
    }
}
