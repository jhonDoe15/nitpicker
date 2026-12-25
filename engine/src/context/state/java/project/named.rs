use super::reflective;
use crate::engine::source::{SourceFile, walk};
use crate::java::calls::words;
use crate::java::types::model::flag;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::Path;

pub const EXPOSED: u32 = flag::PUBLIC | flag::PROTECTED;
pub const STATIC: u32 = flag::STATIC;

pub fn fields<'u>(files: impl Iterator<Item = &'u SourceFile>) -> HashSet<String> {
    let mut found = HashSet::new();
    for file in files {
        walk(file.tree.root_node(), |node| {
            if node.kind() != "field_declaration" {
                return;
            }
            for declarator in crate::java::helpers::declarators(node) {
                found.extend(
                    declarator
                        .child_by_field_name("name")
                        .map(|name| file.text_of(name).to_string()),
                );
            }
        });
    }
    found
}

#[derive(Default)]
pub struct Mentions {
    unread: HashSet<String>,
    quoted: HashSet<String>,
    reflected: HashSet<String>,
}

fn quoted(file: &SourceFile, fields: &HashSet<String>, found: &mut HashSet<String>) {
    walk(file.tree.root_node(), |node| {
        if node.kind() != "string_literal" {
            return;
        }
        let text = file.text_of(node).trim_matches('"');
        let dotted = text.split(['.', '#']);
        found.extend(dotted.filter(|part| fields.contains(*part)).map(str::to_string));
    });
}

impl Mentions {
    pub fn of<'u>(
        project: &Path,
        unread: &[&String],
        files: impl Iterator<Item = &'u SourceFile>,
        fields: &HashSet<String>,
    ) -> Mentions {
        let texts: Vec<String> = unread
            .par_iter()
            .map(|file| {
                let path = project.join(file).to_string_lossy().into_owned();
                String::from_utf8_lossy(&crate::cli::args::read_bytes(&path)).into_owned()
            })
            .collect();
        let mut found = Mentions::default();
        for text in &texts {
            found
                .unread
                .extend(words(text).filter(|word| fields.contains(*word)).map(str::to_string));
        }
        for file in files {
            quoted(file, fields, &mut found.quoted);
            if reflective(file) {
                walk(file.tree.root_node(), |node| {
                    if matches!(node.kind(), "identifier" | "type_identifier") {
                        found.reflected.insert(file.text_of(node).to_string());
                    }
                });
            }
        }
        found
    }

    pub fn unread(&self, field: &str) -> bool {
        self.unread.contains(field)
    }

    pub fn quoted(&self, field: &str) -> bool {
        self.quoted.contains(field)
    }

    pub fn reflected(&self, class: &str) -> bool {
        self.reflected.contains(class)
    }
}
