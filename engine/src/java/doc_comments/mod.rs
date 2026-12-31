mod description;
mod javadoc;
mod members;
mod scopes;
mod tokens;

use std::path::Path;

use rayon::prelude::*;
use serde_json::{Map, Value};

use scopes::Scopes;
use tokens::Kind;
pub use tokens::spaced_as_javascript;

fn comments(source: &str) -> Vec<Value> {
    let (code, docs) = tokens::read(source);
    let scopes = Scopes::of(&code);
    let newlines: Vec<usize> = source.match_indices('\n').map(|(at, _)| at).collect();
    docs.iter()
        .filter_map(|doc| {
            let scope = scopes.at(doc.start);
            if !scope.declarable {
                return None;
            }
            let declared = members::declaration_at(&code, doc.end, &scope)?;
            let text = match doc.kind {
                Kind::Javadoc => javadoc::javadoc_text(&doc.text),
                Kind::Markdown => doc.text.clone(),
            };
            let line = newlines.partition_point(|at| *at < doc.start) + 1;
            Some(description::comment(&text, line, &declared, &scope.chain))
        })
        .collect()
}

fn read(file: &str) -> Option<(String, Value)> {
    let bytes = std::fs::read(Path::new(file)).ok()?;
    let source = tokens::spaced_as_javascript(&String::from_utf8_lossy(&bytes));
    Some((file.to_owned(), Value::Array(comments(&source))))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("java-doc-comments", args);
    let (mut files, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => files = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let files = crate::cli::args::lines(&arguments.required(files, "--files"));
    let out = arguments.required(out, "--out");
    let answer: Map<String, Value> = files
        .par_iter()
        .filter_map(|file| read(file))
        .collect::<Vec<_>>()
        .into_iter()
        .collect();
    crate::cli::args::write(&out, &Value::Object(answer).to_string());
}

#[cfg(test)]
mod tests {
    use super::comments;

    #[test]
    fn names_the_declaration_a_comment_documents() {
        let found = comments("class A {\n  /** Gets it. */\n  int get(final String key) { return 0; }\n}\n");

        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["qualifier"], "A.get(String)");
        assert_eq!(found[0]["line"], 2);
    }
}
