//! Changes that are written as SQL text.
use super::super::names::{is_id, is_secret};
use super::filters::picked;
use super::given::Given;
use super::writes::Write;
use oxc_ast::ast::{CallExpression, Expression, TaggedTemplateExpression};
use oxc_span::{GetSpan, Span};
use regex::Regex;
use std::sync::LazyLock;

static CHANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)^\s*(UPDATE|DELETE)\b").expect("pattern"));
static COMPARED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)["`]?(\w+)["`]?\s*(?:=|\bIN\b)\s*(?:ANY\s*)?\(?\s*(?:\$\d+|\?)?$"#).expect("pattern")
});

/// `db.query('DELETE FROM post WHERE id = $1', [id])`.
pub fn sent(given: &Given, name: &str, sql: &Expression, call: &CallExpression) -> Option<Write> {
    let text = match sql {
        Expression::StringLiteral(text) => text.value.as_str().unwrap_or_default().to_string(),
        Expression::TemplateLiteral(text) => text.quasis.iter().map(|part| part.value.raw.as_str()).collect(),
        _ => return None,
    };
    let change = CHANGE.captures(&text)?;
    let filter = text
        .to_ascii_lowercase()
        .rfind("where")
        .map(|at| &text[at + 5..])
        .unwrap_or_default();
    static BY_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)(\w+)["`]?\s*=\s*(?:\$\d+|\?|:\w+|@\w+)"#).expect("pattern"));
    let names: Vec<String> = BY_ID.captures_iter(filter).map(|found| found[1].to_string()).collect();
    let passed = Span::new(sql.span().end, call.span.end);
    let picked = name != "prepare"
        && names.iter().any(|name| is_id(name))
        && !names.iter().any(|name| is_secret(name))
        && given.is_in(passed);
    Some(Write {
        picked,
        deletes: change[1].eq_ignore_ascii_case("delete"),
        client: None,
    })
}

/// `` sql`DELETE FROM post WHERE id = ${id}` ``.
pub fn of_template(given: &Given, tagged: &TaggedTemplateExpression) -> Option<Write> {
    let quasis = &tagged.quasi.quasis;
    let first = quasis.first()?.value.raw.as_str();
    let change = CHANGE.captures(first)?;
    let (mut filters, mut filtering) = (Vec::new(), false);
    for (part, value) in quasis.iter().zip(&tagged.quasi.expressions) {
        filtering |= part.value.raw.to_ascii_lowercase().contains("where");
        if let Some(column) = COMPARED.captures(part.value.raw.as_str()).filter(|_| filtering) {
            filters.push((column[1].to_string(), value.span()));
        }
    }
    Some(Write {
        picked: picked(given, &filters),
        deletes: change[1].eq_ignore_ascii_case("delete"),
        client: None,
    })
}
