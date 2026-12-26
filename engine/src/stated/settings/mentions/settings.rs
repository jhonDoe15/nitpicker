const OPENINGS: &[&str] = &[
    "$",
    "{",
    ".",
    "%",
    "!",
    "#",
    "$(",
    "(\"",
    "('",
    "env:",
    "env(",
    "printenv ",
    "env \"",
    "env '",
    "env['",
    "env[\"",
];
const STORES: &[&str] = &["secrets.", "vars.", "inputs."];
const NAMING: &[&str] = &["name", "key", "variable", "envvar", "secret", "id"];

fn is_alone(before: &str) -> bool {
    !before.ends_with(|end: char| "${.-_%".contains(end) || end.is_ascii_alphanumeric())
}

fn value_is_open(value: &str, is_mapping: bool) -> bool {
    let value = value.trim_start();
    match value.chars().next() {
        _ if is_mapping => true,
        Some(quote @ ('"' | '\'')) => !value[1..].contains(quote),
        _ => !value.contains(char::is_whitespace),
    }
}

fn sets_itself(before: &str, key: &str) -> bool {
    let start = before
        .rfind(['|', ';'])
        .into_iter()
        .chain(before.rfind("&&"))
        .max()
        .unwrap_or(0);
    let clause = &before[start..];
    clause.match_indices(key).any(|(at, _)| {
        let after = clause[at + key.len()..].trim_start_matches(['"', '\'', ' ', '?', '+']);
        is_alone(clause[..at].trim_end_matches(['"', '\'']))
            && after.starts_with([':', '='])
            && value_is_open(&after[1..], after.starts_with(':'))
    })
}

fn is_named_by_another(before: &str, after: &str) -> bool {
    let quote = before.chars().next_back().filter(|end| ['"', '\''].contains(end));
    let ends = match quote {
        Some(quote) => after.starts_with(quote),
        None => after.trim_end_matches([' ', ',', '\r']).is_empty(),
    };
    let before = quote
        .map_or(before, |quote| before.strip_suffix(quote).unwrap_or(before))
        .trim_end();
    let Some(owner) = before.strip_suffix([':', '=']) else {
        return false;
    };
    let owner = owner.trim_end().trim_end_matches(['"', '\'']);
    let ends_name = |letter: char| !letter.is_ascii_alphanumeric() && letter != '_';
    let owner = owner.rsplit(ends_name).next().unwrap_or_default();
    let is_variable = owner.bytes().all(|byte| !byte.is_ascii_lowercase());
    ends && !is_variable && !NAMING.contains(&owner.to_ascii_lowercase().as_str())
}

pub fn reads(path: &str, (before, rest): (&str, &str), key: &str) -> bool {
    let after = &rest[key.len().min(rest.len())..];
    if path.ends_with(".mdx") {
        return before.ends_with('.');
    }
    if before.trim_start().starts_with('#') || STORES.iter().any(|store| before.ends_with(store)) {
        return false;
    }
    let calculated = before.rfind("$((").is_some_and(|at| !before[at..].contains("))"));
    let refers = calculated || OPENINGS.iter().any(|opening| before.ends_with(opening));
    (refers && !sets_itself(before, key)) || is_named_by_another(before, after)
}
