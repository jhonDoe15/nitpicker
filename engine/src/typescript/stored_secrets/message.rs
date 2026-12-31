//! What a finding says.
use super::value::{Flavour, Library, Row};

fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => quoted.concat(),
    }
}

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

/// The message for `secrets` of `row`, sent from the module `here`.
pub fn message(row: &Row, secrets: &[String], query_file: Option<&str>, token: bool, excluding: bool) -> String {
    let (them, removes) = match secrets.len() {
        1 => ("it", "removes it"),
        _ => ("them", "removes them"),
    };
    let returns = row.query.as_ref().map(|(query, _)| {
        let place = query_file.map_or_else(String::new, |file| format!(" in `{file}`"));
        format!("`{query}`{place} returns {them}")
    });
    let returns = returns.unwrap_or_else(|| format!("the row holds {them}"));
    let goes = match (token, secrets.len()) {
        (true, 1) => "goes into a signed token",
        (true, _) => "go into a signed token",
        (false, 1) => "is sent to the client",
        (false, _) => "are sent to the client",
    };
    let reader = match token {
        true => "everyone who holds the token",
        false => "everyone who can call this",
    };
    format!(
        "{} of `{}` {goes}: {returns} and nothing {removes} before the answer, so {reader} can read {them}. {}Leave \
         {them} out of the query {}, or send only the fields that the client needs.",
        listed(secrets),
        row.model,
        failed(row, excluding, secrets).unwrap_or_default(),
        advice(row.library, secrets)
    )
}
