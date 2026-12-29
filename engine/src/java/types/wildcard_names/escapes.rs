use super::super::super_wildcards::harmless_escapes;
use super::has_word;
use crate::engine::source::{SourceFile, walk};
use std::collections::HashSet;

pub fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = text[at..].find("\\u") {
        let start = at + found;
        let slashes = bytes[..start].iter().rev().take_while(|byte| **byte == b'\\').count();
        let mut digits = start + 2;
        while bytes.get(digits) == Some(&b'u') {
            digits += 1;
        }
        let code = text
            .get(digits..digits + 4)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32);
        match code {
            Some(character) if slashes % 2 == 0 => {
                out.push_str(&text[at..start]);
                out.push(character);
                at = digits + 4;
            }
            _ => {
                out.push_str(&text[at..start + 2]);
                at = start + 2;
            }
        }
    }
    out.push_str(&text[at..]);
    out
}

pub fn spells_wildcard(text: &str) -> bool {
    text.match_indices("super").any(|(at, _)| {
        let before = text[..at].trim_end();
        before.ends_with('?') || before.ends_with('/')
    })
}

fn ends_wildcard(text: &str) -> bool {
    text.strip_suffix("super").is_some_and(|before| {
        let before = before.trim_end();
        before.ends_with('?') || before.ends_with('/')
    })
}

pub(super) fn escapes_matter(file: &SourceFile, words: &HashSet<String>) -> bool {
    if !file.text.contains("\\u") || harmless_escapes(file) {
        return false;
    }
    let text = decoded(&file.text);
    let count = |text: &str| {
        text.match_indices("super")
            .filter(|(at, _)| ends_wildcard(&text[..at + 5]))
            .count()
    };
    if count(&text) != count(&file.text) || words.iter().any(|word| has_word(&text, word)) {
        return true;
    }
    file.text.contains("super")
        && outer_arguments_match(file, |arguments| {
            arguments.contains("super") && arguments.contains("\\u")
        })
}

fn outer_arguments_match(file: &SourceFile, mut matches: impl FnMut(&str) -> bool) -> bool {
    let mut end = 0;
    let mut found = false;
    walk(file.tree.root_node(), |node| {
        if found || node.start_byte() < end || node.kind() != "type_arguments" {
            return;
        }
        end = node.end_byte();
        found = matches(file.text_of(node));
    });
    found
}

#[cfg(test)]
mod tests {
    use super::{SourceFile, decoded, escapes_matter, outer_arguments_match, spells_wildcard};
    use crate::engine::runner::parse_text;
    use crate::engine::source::FILE_WALKS;
    use std::collections::HashSet;

    fn source(body: &str) -> SourceFile {
        let text = format!("class Lexer {{ {body} }}");
        let tree = parse_text(&text, &crate::java::Java).expect("Java tree");
        assert!(!tree.root_node().has_error(), "{body}");
        SourceFile {
            path: "Lexer.java".into(),
            text,
            tree,
            names: Default::default(),
            lone_returns: Vec::new(),
            above: Default::default(),
            patterns: Default::default(),
        }
    }

    #[test]
    fn escapes_and_super_must_share_an_argument_list() {
        for (body, expected) in [
            (r"List<? super \u0054> a;", true),
            (r"Map<List<? super T>, List<\u0054>> a;", true),
            (r"List<? super T> a; List<\u0054> b;", false),
            (r#"String s = "? \u0073uper T";"#, true),
        ] {
            assert_eq!(escapes_matter(&source(body), &HashSet::new()), expected, "{body}");
        }
    }

    #[test]
    fn lexer_table_escapes_cost_one_walk_and_only_outer_argument_lists_are_read() {
        let pieces = "\"\\u0000\\u0001\" +\n".repeat(1500);
        let file = source(&format!(
            "List<List<? super T>> a; List<T> b; static final String DATA = {pieces}\"\";"
        ));
        let before = FILE_WALKS.get();
        assert!(!escapes_matter(&file, &HashSet::new()));
        assert_eq!(FILE_WALKS.get() - before, 1);
        let mut lists = Vec::new();
        assert!(!outer_arguments_match(&file, |list| {
            lists.push(list.to_owned());
            false
        }));
        assert_eq!(lists, ["<List<? super T>>", "<T>"]);
    }

    #[test]
    fn decodes_escapes_as_javac_reads_them() {
        assert_eq!(decoded(r"a? b\\u003f c\uuu0041"), r"a? b\\u003f cA");
        assert_eq!(decoded(r"bad \u00g1"), r"bad \u00g1");
    }

    #[test]
    fn finds_super_after_a_question_mark_or_a_comment() {
        assert!(spells_wildcard("List<?  super T>"));
        assert!(spells_wildcard("List<? /* x */ super T>"));
        assert!(!spells_wildcard("super(1); super.run();"));
    }
}
