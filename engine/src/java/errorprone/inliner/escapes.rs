use tree_sitter::Node;

/// A unicode escape javac reads where the engine's parse does not. A `\u` after an odd run of backslashes is no
/// escape. In a comment only an escape that could end the comment or move a line matters (a line end, `*`, `/`) or one
/// javac rejects; in a string or character literal one that stands for a quote, a backslash or a line end; anywhere
/// else every escape. A malformed escape, or one that stands for a backslash (which can start another escape), always
/// matters. Error Prone sees other code there.
pub(super) fn unsafe_escapes(text: &str, root: Node) -> bool {
    text.match_indices("\\u").any(|(at, _)| {
        if text[..at].bytes().rev().take_while(|byte| *byte == b'\\').count() % 2 == 1 {
            return false;
        }
        let digits: String = text[at + 1..].trim_start_matches('u').chars().take(4).collect();
        let hex = digits.len() == 4 && digits.chars().all(|digit| digit.is_ascii_hexdigit());
        let decoded = u32::from_str_radix(&digits, 16)
            .ok()
            .filter(|_| hex)
            .and_then(|code| match code {
                0xD800..=0xDFFF => Some(char::REPLACEMENT_CHARACTER),
                code => char::from_u32(code),
            });
        let Some(character) = decoded.filter(|character| *character != '\\') else {
            return true;
        };
        let line_end = matches!(character, '\n' | '\r');
        let Some(node) = root.descendant_for_byte_range(at, at + 2) else {
            return true;
        };
        match node.kind() {
            "line_comment" => line_end,
            "block_comment" => line_end || matches!(character, '*' | '/'),
            _ => {
                let literal = crate::engine::source::ancestor(node, &["string_literal", "character_literal"])
                    .or(Some(node).filter(|node| matches!(node.kind(), "string_literal" | "character_literal")));
                literal.is_none() || line_end || matches!(character, '"' | '\\' | '\'')
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::unsafe_escapes;

    fn unsafe_in(source: &str) -> bool {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .expect("java grammar");
        let tree = parser.parse(source, None).expect("parse");
        unsafe_escapes(source, tree.root_node())
    }

    #[test]
    fn escapes_javac_does_not_decode_or_that_stay_in_a_comment_are_safe() {
        assert!(!unsafe_in("class A { String s = \"\\\\u0022\"; }"));
        assert!(!unsafe_in("/** C:\\\\users */ class A {}"));
        assert!(!unsafe_in("/** caf\\u00e9 */ class A {}"));
        assert!(!unsafe_in("class A { // caf\\u00e9 and \\u002a\\u002f\n}"));
        assert!(!unsafe_in("class A { String s = \"caf\\u00e9\"; }"));
        assert!(!unsafe_in(
            "class A { String s = \"\\uD83D\\uDCA9\"; char c = '\\uDBFF'; }"
        ));
        assert!(!unsafe_in("class A { // \\uD83D\n}"));
    }

    #[test]
    fn escapes_that_change_what_javac_reads_hand_back() {
        assert!(unsafe_in("class A { // end\\u000a int x; \n}"));
        assert!(unsafe_in("class A { /* end \\u002a\\u002f int x; */ }"));
        assert!(unsafe_in("/** C:\\users */ class A {}"));
        assert!(unsafe_in("class A { String s = \"\\u0022\"; }"));
        assert!(unsafe_in("class A { int caf\\u00e9 = 1; }"));
        assert!(unsafe_in("class A { int a\\uD83D = 1; }"));
        assert!(unsafe_in("class A { String s = \"\\\\\\u0022\"; }"));
        assert!(unsafe_in("class A { // \\u005c\\\\u000a int x;\n}"));
        assert!(unsafe_in("class A { // \\u+123\n}"));
    }
}
