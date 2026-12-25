use super::{Id, Kind, Look, Pattern, SetKind, parse};

/// The tree in the compact form `engine/parity/regexp-ast-expected.mts` writes for regexpp's.
pub fn shape(pattern: &Pattern, id: Id) -> String {
    let node = pattern.node(id);
    let extra = match node.kind {
        Kind::Character => format!("{}", node.value),
        Kind::Quantifier => format!("{},{},{}", node.min, node.max, node.greedy),
        Kind::Assertion(look) => format!("{look:?},{}", node.negate),
        Kind::CharacterSet(set) => format!("{set:?},{},{}", node.negate, set == SetKind::Property && node.strings),
        Kind::CharacterClass => format!("{},{}", node.negate, node.unicode_sets),
        Kind::ExpressionCharacterClass => format!("{}", node.negate),
        Kind::CapturingGroup => node.name.clone().unwrap_or_default(),
        Kind::Backreference => node
            .resolved
            .iter()
            .map(|group| pattern.node(*group).start.to_string())
            .collect::<Vec<_>>()
            .join("/"),
        _ => String::new(),
    };
    let children: Vec<String> = node.children.iter().map(|child| shape(pattern, *child)).collect();
    let kind = format!("{:?}", node.kind);
    let kind = kind.split('(').next().unwrap_or_default();
    format!("{kind}[{},{}]{{{extra}}}({})", node.start, node.end, children.join(" "))
}

fn tree(source: &str, flags: &str) -> String {
    parse(source, flags.contains('u'), flags.contains('v'))
        .map_or_else(|| "invalid".to_string(), |pattern| shape(&pattern, 0))
}

#[test]
fn nests_set_operations_to_the_left() {
    let shaped = tree("[a&&b&&c]", "v");
    assert!(shaped.starts_with("Pattern[0,9]{}(Alternative[0,9]{}(ExpressionCharacterClass[0,9]{false}(ClassIntersection[1,8]{}(ClassIntersection[1,5]{}"), "{shaped}");
}

#[test]
fn splits_an_astral_character_without_u() {
    let shaped = tree("😀+", "");
    assert_eq!(
        shaped,
        "Pattern[0,3]{}(Alternative[0,3]{}(Character[0,1]{55357}() Quantifier[1,3]{1,inf,true}(Character[1,2]{56832}())))"
    );
}

#[test]
fn reads_an_empty_pattern_as_one_empty_alternative() {
    assert_eq!(tree("", ""), "Pattern[0,0]{}(Alternative[0,0]{}())");
    assert_eq!(format!("{:?}", Kind::Assertion(Look::Word)), "Assertion(Word)");
}

/// Writes the tree of each `[source, flags]` line of `$REGEXP_AST_CASES` to `$REGEXP_AST_OUT`, for comparison with
/// regexpp's on many patterns.
#[test]
#[ignore = "run by hand with REGEXP_AST_CASES and REGEXP_AST_OUT"]
fn writes_trees_for_comparison() {
    let cases = std::fs::read_to_string(std::env::var("REGEXP_AST_CASES").expect("cases")).expect("read");
    let mut out = String::new();
    for line in cases.lines() {
        let (source, flags): (String, String) = serde_json::from_str(line).expect("case");
        out.push_str(&tree(&source, &flags));
        out.push('\n');
    }
    std::fs::write(std::env::var("REGEXP_AST_OUT").expect("out"), out).expect("write");
}
