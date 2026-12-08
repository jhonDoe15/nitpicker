const NAMES: &str = include_str!("../../../tests/rules/pmd-node-names.txt");

pub fn kinds() -> impl Iterator<Item = &'static str> {
    NAMES.lines().filter(|line| !line.is_empty())
}

const PLACES: &[(&str, &str)] = &[
    ("class P { Object f = (\n", "\n); }"),
    ("class P { void m() {\n", "\n} }"),
    ("class P { void m() {\n", ";\n} }"),
    ("class P {\n", "\n}"),
    ("class P {\n", "\nvoid m() {} }"),
    ("", ""),
];

/// Parses a snippet as an expression, statements, a class member, an annotation or a compilation unit, the first
/// that fits without the snippet closing what surrounds it.
pub fn pattern(snippet: &str) -> Result<(), String> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_java::LANGUAGE.into()).map_err(|error| error.to_string())?;
    let trimmed = snippet.trim();
    if trimmed.is_empty() {
        return Err("the pattern is empty".into());
    }
    let fits = |(before, after): &(&str, &str)| {
        let Some(tree) = parser.parse(format!("{before}{trimmed}{after}"), None) else { return false };
        let root = tree.root_node();
        let (start, end) = (before.len(), before.len() + trimmed.len());
        !root.has_error() && root.descendant_for_byte_range(start, end).is_some_and(|holder| whole(holder, start, end))
    };
    match PLACES.iter().any(fits) {
        true => Ok(()),
        false => Err("it is no Java expression, statement, member, annotation or compilation unit".into()),
    }
}

/// Whether the children of `holder` that touch `start..end` all lie inside it, so the snippet is a run of whole
/// nodes and does not close a node it did not open.
fn whole(holder: tree_sitter::Node, start: usize, end: usize) -> bool {
    if holder.start_byte() == start && holder.end_byte() == end {
        return true;
    }
    let mut cursor = holder.walk();
    let touching: Vec<_> = holder.children(&mut cursor).filter(|child| child.end_byte() > start && child.start_byte() < end).collect();
    !touching.is_empty() && touching.iter().all(|child| child.start_byte() >= start && child.end_byte() <= end)
}

/// The element names a query asks for that PMD 7's Java tree does not have.
pub fn unknown_names(query: &str) -> Result<Vec<String>, String> {
    let (expr, _) = crate::java::pmd::xpath::parse::Parser::parse(query, Vec::new())?;
    let step = regex::Regex::new(r#"Step\((\w+), Named\("([^"]+)"\)"#).expect("regex");
    let shape = format!("{expr:?}");
    let named = step.captures_iter(&shape).filter(|found| &found[1] != "Attribute" && !found[2].contains(':'));
    Ok(named.map(|found| found[2].to_string()).filter(|name| !kinds().any(|known| known == name)).collect())
}

