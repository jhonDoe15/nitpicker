use super::can_absorb;
use super::parser::Parser;
use crate::typescript::rules::regexp::analysis::Flags;
use crate::typescript::rules::regexp::ast::{Id, Kind, Pattern, parse};

fn quantifier(pattern: &Pattern, raw: &str) -> Id {
    (0..pattern.nodes.len())
        .find(|id| pattern.node(*id).kind == Kind::Quantifier && pattern.raw(*id).as_deref() == Some(raw))
        .unwrap_or_else(|| panic!("no quantifier {raw}"))
}

/// `canAbsorbElementFormal(Q, E)` with `E` the element of the second quantifier, as refa 0.12.1 answers it.
fn absorbs(source: &str, flags: &str, quantified: &str, after: &str) -> Option<bool> {
    let pattern = parse(source, flags.contains('u'), flags.contains('v')).expect("pattern");
    let mut parser = Parser::new(&pattern, Flags::of(flags));
    let (one, other) = (quantifier(&pattern, quantified), quantifier(&pattern, after));
    can_absorb(&mut parser, one, pattern.element(other)).expect("followed")
}

#[test]
fn compares_the_languages_of_the_quantifier_and_the_quantifier_then_the_element() {
    assert_eq!(absorbs("(?:ab)+(?:ab)*", "", "(?:ab)+", "(?:ab)*"), Some(true));
    assert_eq!(absorbs("(?:ab)+(?:ba)*", "", "(?:ab)+", "(?:ba)*"), Some(false));
    assert_eq!(absorbs("(?:a|b{2})+a{0,3}", "i", "(?:a|b{2})+", "a{0,3}"), Some(true));
    assert_eq!(
        absorbs("(?:a|b){333}c+(?:a|b)*", "", "(?:a|b){333}", "(?:a|b)*"),
        Some(false)
    );
}

#[test]
fn keeps_refas_walk_that_counts_a_node_met_again_as_equal() {
    assert_eq!(absorbs("(A{2}){2,}A{0,2}", "", "(A{2}){2,}", "A{0,2}"), Some(true));
}

#[test]
fn gives_up_past_a_thousand_nodes_as_refa_does() {
    assert_eq!(
        absorbs("(?:[a-f]{199}){2,}[a-f]?", "", "(?:[a-f]{199}){2,}", "[a-f]?"),
        Some(false)
    );
    assert_eq!(
        absorbs("(?:[a-f]{499}){2,}[a-f]?", "", "(?:[a-f]{499}){2,}", "[a-f]?"),
        None
    );
}

#[test]
fn resolves_constant_backreferences_and_gives_up_on_others() {
    assert_eq!(absorbs(r"(x)(?:\1y)+(?:xy)*", "", r"(?:\1y)+", "(?:xy)*"), Some(true));
    assert_eq!(absorbs(r"(a|b)(?:\1c)+(?:ac)*", "", r"(?:\1c)+", "(?:ac)*"), None);
}

#[test]
fn gives_up_on_unicode_sets_where_refas_parser_keeps_the_utf16_maximum() {
    assert_eq!(absorbs("(?:ab|cd)+(?:ab)?", "v", "(?:ab|cd)+", "(?:ab)?"), None);
}
