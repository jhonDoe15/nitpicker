//! What a finding says.
use super::value::{Flavour, Library, Row};
use crate::wording::quoted_list;

fn advice(library: Library, secrets: &[String]) -> String {
    let each = |shape: fn(&String) -> String| secrets.iter().map(shape).collect::<Vec<_>>().join(", ");
    match library {
        Library::Prisma => format!("with `omit: {{ {} }}`", each(|name| format!("{name}: true"))),
        Library::Drizzle => format!("with `columns: {{ {} }}`", each(|name| format!("{name}: false"))),
        Library::Mongoose => format!(
            "with `.select('{}')`",
            each(|name| format!("-{name}")).replace(", ", " ")
        ),
        Library::Sequelize => format!(
            "with `attributes: {{ exclude: [{}] }}`",
            each(|name| format!("'{name}'"))
        ),
        Library::TypeOrm => "with a `select` that names the other columns".to_string(),
        Library::Sql => "by naming the other columns in it".to_string(),
    }
}

fn failed(row: &Row, excluding: bool, secrets: &[String]) -> Option<&'static str> {
    if row.failed_delete {
        return Some(match row.flavour {
            Flavour::Instance => "`delete` removes nothing from a Sequelize instance. ",
            _ => "`delete` removes nothing from a Mongoose document. ",
        });
    }
    let excluded = secrets.iter().any(|name| row.excluded.contains(name));
    (excluded && !excluding).then_some("`@Exclude()` has no effect without `ClassSerializerInterceptor`. ")
}

/// Where a finding's secrets go.
pub struct Told<'a> {
    pub secrets: &'a [String],
    pub query_file: Option<&'a str>,
    pub token: bool,
    pub excluding: bool,
}

fn returned(row: &Row, query_file: Option<&str>, them: &str) -> String {
    let returns = row.query.as_ref().map(|site| {
        let place = query_file.map_or_else(String::new, |file| format!(" in `{file}`"));
        format!("`{}`{place} returns {them}", site.query)
    });
    returns.unwrap_or_else(|| format!("the row holds {them}"))
}

fn destination(token: bool, one: bool) -> (&'static str, &'static str) {
    let goes = match (token, one) {
        (true, true) => "goes into a signed token",
        (true, false) => "go into a signed token",
        (false, true) => "is sent to the client",
        (false, false) => "are sent to the client",
    };
    let reader = if token {
        "everyone who holds the token"
    } else {
        "everyone who can call this"
    };
    (goes, reader)
}

/// The message for the secrets of `row`, sent from the module being reported.
pub fn message(row: &Row, told: &Told) -> String {
    let one = told.secrets.len() == 1;
    let (them, removes) = if one {
        ("it", "removes it")
    } else {
        ("them", "removes them")
    };
    let returns = returned(row, told.query_file, them);
    let (goes, reader) = destination(told.token, one);
    format!(
        "{} of `{}` {goes}: {returns} and nothing {removes} before the answer, so {reader} can read {them}. {}Leave \
         {them} out of the query {}, or send only the fields that the client needs.",
        quoted_list(told.secrets),
        row.model,
        failed(row, told.excluding, told.secrets).unwrap_or_default(),
        advice(row.library, told.secrets)
    )
}
