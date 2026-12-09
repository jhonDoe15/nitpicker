use super::super::syntax_error;
use super::rewrite;

fn shown(pattern: &str, jdk: u32) -> Option<String> {
    let points: Vec<u32> = pattern.chars().map(u32::from).collect();
    rewrite(&points, jdk).map(|out| out.iter().filter_map(|point| char::from_u32(*point)).collect())
}

#[test]
fn spells_out_each_canonically_equivalent_form() {
    assert_eq!(shown("\u{e9}x", 21).as_deref(), Some("(?:\u{e9}|e\u{301})x"));
    let spelled = "(?:a\u{323}\u{301}|\u{1ea1}\u{301}|a\u{301}\u{323}|\u{e1}\u{323})";
    assert_eq!(shown("a\u{323}\u{301}", 27).as_deref(), Some(spelled));
    assert_eq!(shown("[e\u{301}]\u{301}(", 25).as_deref(), Some("[\u{e9}]\u{301}("));
    assert_eq!(shown("][e\u{301}]", 25).as_deref(), Some("][(?:e\u{301}|\u{e9})]"));
}

#[test]
fn reports_what_the_rewritten_pattern_throws() {
    let message = syntax_error("\u{e9})", 128, 21).expect("unmatched");
    assert_eq!(message, "Unmatched closing ')' near index 7\n(?:\u{e9}|e\u{301}))\n       ^");
}

#[test]
fn says_nothing_where_the_model_cannot_tell() {
    assert_eq!(shown("\u{ac00}", 21), None);
    assert_eq!(shown("a\u{903}", 21), None);
    assert_eq!(shown("\u{1d15e}", 21), None);
    assert_eq!(shown("\u{e9}", 17), None);
    assert_eq!(syntax_error("\u{ac00})", 128, 21), None);
    assert_eq!(shown(&format!("a{}", "\u{301}\u{302}\u{303}\u{304}\u{305}\u{306}\u{307}"), 21), None);
}
