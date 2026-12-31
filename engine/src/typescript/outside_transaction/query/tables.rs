use oxc_ast::ast::{Argument, Expression};
use oxc_span::GetSpan;
use regex::Regex;
use std::sync::LazyLock;

static WRITTEN: LazyLock<Regex> = LazyLock::new(|| {
    let verbs = r"insert\s+(?:ignore\s+)?into|update|delete\s+from|merge\s+into|truncate(?:\s+table)?";
    let table = r#"\s+["`]?(?:\w+["`]?\.["`]?)?(\w+)"#;
    Regex::new(&format!(r"(?i)\b(?:{verbs}){table}")).expect("valid")
});
static READ: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bfrom\s+["`]?(?:\w+["`]?\.["`]?)?(\w+)"#).expect("valid"));

const KEPT: &[&str] = &[
    "audit",
    "log",
    "logs",
    "attempt",
    "attempts",
    "counter",
    "counters",
    "sequence",
    "sequences",
    "lock",
    "locks",
    "idempotency",
];

fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut lower = false;
    for character in name.chars() {
        if !character.is_alphanumeric() || (character.is_uppercase() && lower) {
            words.push(String::new());
        }
        lower = character.is_lowercase() || character.is_numeric();
        if character.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.push(character.to_ascii_lowercase());
        }
    }
    words
}

pub fn survives_rollback(table: &str) -> bool {
    words(table).iter().any(|word| KEPT.contains(&word.as_str()))
}

fn unwrapped<'a>(given: &'a Expression<'a>) -> &'a Expression<'a> {
    let Expression::CallExpression(call) = given.get_inner_expression() else {
        return given;
    };
    let raw = call
        .callee
        .get_inner_expression()
        .as_member_expression()
        .is_some_and(|member| member.static_property_name().is_some_and(|name| name == "raw"));
    let inner = call.arguments.first().and_then(Argument::as_expression);
    inner.filter(|_| raw).unwrap_or(given)
}

pub fn sql_of(given: &Expression, text: &str) -> String {
    let given = unwrapped(given);
    let span = given.span();
    let written = &text[span.start as usize..span.end as usize];
    let written = written.strip_prefix("sql").unwrap_or(written);
    written.trim_matches(['\'', '"', '`', ' ', '\n']).to_string()
}

pub fn read_sql(sql: &str) -> Option<(bool, String)> {
    let sql = sql.trim_start_matches(['\'', '"', '`', ' ', '\n', '\r', '\t', '(']);
    let first = sql.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
    if matches!(first.as_str(), "CREATE" | "ALTER" | "DROP") {
        return None;
    }
    if let Some(found) = WRITTEN.captures(sql).filter(|_| first != "SELECT") {
        return Some((true, found[1].to_string()));
    }
    let table = READ
        .captures(sql)
        .map_or_else(String::new, |found| found[1].to_string());
    Some((false, table))
}
