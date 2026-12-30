use super::{Kind, tokenize};

fn texts(source: &str, kotlin: bool) -> Vec<&str> {
    tokenize(source, kotlin).iter().map(|token| token.text).collect()
}

fn kinds(source: &str) -> Vec<Kind> {
    tokenize(source, false).iter().map(|token| token.kind).collect()
}

#[test]
fn takes_the_longest_operator_first() {
    assert_eq!(
        texts("a >>>= b >> c -> d?.e ..< f", true),
        ["a", ">>>=", "b", ">", ">", "c", "->", "d", "?.", "e", "..<", "f"]
    );
}

#[test]
fn reads_numbers_with_their_suffixes() {
    assert_eq!(
        texts("0xFFL 1_000.5e+3f .5d 1..2 7.toLong()", false),
        [
            "0xFFL",
            "1_000.5e+3f",
            ".5d",
            "1",
            "..",
            "2",
            "7",
            ".",
            "toLong",
            "(",
            ")"
        ]
    );
}

#[test]
fn reads_characters_only_when_they_are_closed() {
    assert_eq!(kinds("'a' '\\'' '\\u0041'"), [Kind::Char; 3]);
    assert_eq!(texts("'a\nb", false), ["'", "a", "b"]);
}

#[test]
fn keeps_names_in_backticks_and_other_alphabets_whole() {
    assert_eq!(
        texts("`a name` größe größe2 ٣", true),
        ["`a name`", "größe", "größe2", "٣"]
    );
}

#[test]
fn ends_a_plain_string_at_the_line_break() {
    assert_eq!(texts("\"a\\\"b\" \"open\nc", false), ["\"a\\\"b\"", "\"open", "c"]);
    assert_eq!(
        texts("\"\"\"a \"b\" \\\"\"\" c\"\"\" d", false),
        ["\"\"\"a \"b\" \\\"\"\" c\"\"\"", "d"]
    );
}

#[test]
fn reads_the_code_of_a_kotlin_template_as_part_of_the_string() {
    let string = "\"a ${b.map { \"}\" + '}' /* } */ }} c\"";
    assert_eq!(texts(&format!("{string} d"), true), [string, "d"]);
    assert_eq!(texts("\"${a\" d", true), ["\"${a\" d"]);
    assert_eq!(texts("\"\"\"${\"x\"}\"\"\"\" d", true), ["\"\"\"${\"x\"}\"\"\"\"", "d"]);
    assert_eq!(texts("\"${ // }\n b } c\" d", true), ["\"${ // }\n b } c\"", "d"]);
}

#[test]
fn nests_block_comments_only_in_kotlin() {
    let source = "a /* b /* c */ d */ e";
    assert_eq!(texts(source, true), ["a", "e"]);
    assert_eq!(texts(source, false), ["a", "d", "*", "/", "e"]);
    assert_eq!(texts("a /* b", false), ["a"]);
}

#[test]
fn counts_lines_through_comments_and_strings() {
    let lines: Vec<u32> = tokenize("a\n/* one\ntwo */ b\n\nc", false)
        .iter()
        .map(|token| token.line)
        .collect();
    assert_eq!(lines, [1, 3, 5]);
}
