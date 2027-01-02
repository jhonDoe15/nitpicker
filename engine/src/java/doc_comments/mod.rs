mod description;
mod javadoc;
mod members;
mod scopes;
mod tokens;

use serde_json::Value;

use scopes::Scopes;
use tokens::Kind;

use crate::java::source_text::{answer_per_file, spaced_as_javascript};

fn comments(source: &str) -> Vec<Value> {
    let (code, docs) = tokens::read(&spaced_as_javascript(source), source);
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

pub fn run(args: &[String]) {
    answer_per_file("java-doc-comments", args, comments);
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
