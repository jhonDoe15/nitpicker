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

/// A snippet with a `;` after each metavariable that stands alone on a line or alone in braces, so `{ $$$BODY }`
/// reads as a block of statements.
pub fn prepared(snippet: &str) -> String {
    static ALONE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?m)^([ \t]*\$(?:\$\$)?[A-Z_][A-Z0-9_]*)[ \t]*$").expect("regex")
    });
    static BRACED: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{(\s*\$(?:\$\$)?[A-Z_][A-Z0-9_]*)\s*\}").expect("regex"));
    let trimmed = snippet.trim();
    let lined = if trimmed.contains('\n') {
        ALONE.replace_all(trimmed, "$1;").into_owned()
    } else {
        trimmed.to_string()
    };
    BRACED.replace_all(&lined, "{$1; }").into_owned()
}

/// The snippet inside the first place it fits as an expression, statements, a class member, an annotation or a
/// compilation unit without closing what surrounds it: the whole text, and where the snippet starts and ends in it.
pub fn placed(snippet: &str) -> Result<(String, usize, usize), String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|error| error.to_string())?;
    if snippet.trim().is_empty() {
        return Err("the pattern is empty".into());
    }
    let mut fits = |trimmed: &str, (before, after): &(&str, &str)| {
        let Some(tree) = parser.parse(format!("{before}{trimmed}{after}"), None) else {
            return false;
        };
        let root = tree.root_node();
        let (start, end) = (before.len(), before.len() + trimmed.len());
        !root.has_error()
            && root
                .descendant_for_byte_range(start, end)
                .is_some_and(|holder| whole(holder, start, end))
    };
    static MEMBER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^(?:@[\w.]+(?:\([^)]*\))?\s+)*(?:public|protected|private|static|abstract|native|transient|volatile|default)\b").expect("regex")
    });
    for trimmed in [snippet.trim().to_string(), prepared(snippet)] {
        let member = MEMBER.is_match(&trimmed);
        let unit = trimmed.starts_with("import ") || trimmed.starts_with("package ");
        let allowed = |(before, _): &&(&str, &str)| {
            if unit {
                before.is_empty()
            } else {
                !(member && before.ends_with("void m() {\n"))
            }
        };
        if let Some((before, after)) = PLACES.iter().filter(allowed).find(|place| fits(&trimmed, place)) {
            return Ok((
                format!("{before}{trimmed}{after}"),
                before.len(),
                before.len() + trimmed.len(),
            ));
        }
    }
    Err("it is no Java expression, statement, member, annotation or compilation unit".into())
}

/// The PMD node kind a snippet stands for, or none when it is a metavariable, or why it cannot be a pattern.
pub fn pattern(snippet: &str) -> Result<Option<String>, String> {
    let compiled = crate::custom::java::pattern::compile(snippet)?;
    Ok(compiled.kind().map(str::to_string))
}

/// Whether the children of `holder` that touch `start..end` all lie inside it, so the snippet is a run of whole
/// nodes and does not close a node it did not open.
fn whole(holder: tree_sitter::Node, start: usize, end: usize) -> bool {
    if holder.start_byte() == start && holder.end_byte() == end {
        return true;
    }
    let mut cursor = holder.walk();
    let touching: Vec<_> = holder
        .children(&mut cursor)
        .filter(|child| child.end_byte() > start && child.start_byte() < end)
        .collect();
    !touching.is_empty()
        && touching
            .iter()
            .all(|child| child.start_byte() >= start && child.end_byte() <= end)
}

/// The element names a query asks for that PMD 7's Java tree does not have.
pub fn unknown_names(query: &str) -> Result<Vec<String>, String> {
    let (expr, _) = crate::java::pmd::xpath::parse::Parser::parse(query, Vec::new())?;
    let step = regex::Regex::new(r#"Step\((\w+), Named\("([^"]+)"\)"#).expect("regex");
    let shape = format!("{expr:?}");
    let named = step
        .captures_iter(&shape)
        .filter(|found| &found[1] != "Attribute" && !found[2].contains(':'));
    Ok(named
        .map(|found| found[2].to_string())
        .filter(|name| !kinds().any(|known| known == name))
        .collect())
}

/// Why the engine cannot answer a query on its own, if it cannot: a function or element outside the set its XPath
/// support is proven on. A custom rule has no PMD to hand the query back to.
pub fn unproven(query: &str) -> Option<String> {
    let (expr, _) = crate::java::pmd::xpath::parse::Parser::parse(query, Vec::new()).ok()?;
    let mut facts = crate::java::pmd::xpath::vouched::Facts::default();
    crate::java::pmd::xpath::vouched::used(&expr, &mut facts);
    crate::java::pmd::xpath::vouched::outside(&facts)
}

pub fn unrecorded(query: &str) -> Option<String> {
    let (expr, _) = crate::java::pmd::xpath::parse::Parser::parse(query, Vec::new()).ok()?;
    crate::java::pmd::xpath::attributes::unrecorded(&expr)
}
