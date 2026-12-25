use super::sources::{keys_below, places_of};
use crate::wording::things::singular;
use crate::wording::words;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const NOT_COLUMNS: &[&str] = &[
    "constraint",
    "unique",
    "primary",
    "foreign",
    "check",
    "key",
    "index",
    "exclude",
];

pub type Keys = HashMap<String, Vec<Vec<String>>>;

#[derive(Default)]
pub struct UniqueKeys(HashMap<PathBuf, Keys>);

fn name_of(text: &str) -> String {
    let end = text
        .find(|letter: char| letter.is_whitespace() || "(),;".contains(letter))
        .unwrap_or(text.len());
    let name = text[..end].rsplit('.').next().unwrap_or_default();
    name.trim_matches(['"', '`', '\'', '[', ']']).to_string()
}

pub fn table_key(name: &str) -> String {
    let mut words = words(name);
    if let Some(last) = words.last_mut() {
        *last = singular(last);
    }
    words.join("_")
}

fn columns(text: &str) -> Option<Vec<String>> {
    let (_, rest) = text.split_once('(')?;
    let (inner, _) = rest.split_once(')')?;
    (!inner.contains('(')).then(|| inner.split(',').map(|column| name_of(column.trim())).collect())
}

pub fn parts(body: &str) -> Vec<&str> {
    let (mut depth, mut start, mut found) = (0_i32, 0, Vec::new());
    for (at, letter) in body.char_indices() {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(body[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    found.push(body[start..].trim());
    found
}

fn key_in(part: &str) -> Option<Vec<String>> {
    let first = part
        .split(|letter: char| letter.is_whitespace() || letter == '(')
        .next()
        .unwrap_or_default();
    let sign = [" unique", " primary key"]
        .into_iter()
        .find_map(|sign| format!(" {part}").find(sign))?;
    if NOT_COLUMNS.contains(&first) {
        columns(&part[sign.min(part.len())..])
    } else {
        Some(vec![name_of(part)])
    }
}

fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(start)?.trim_start();
    let signs = ["if not exists ", "if exists ", "only "];
    Some(
        signs
            .iter()
            .fold(rest, |rest, word| rest.strip_prefix(word).unwrap_or(rest)),
    )
}

pub fn learn(source: &str, known: &mut Keys) {
    let lines = source.lines().map(|line| line.split("--").next().unwrap_or_default());
    let text = lines
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    for statement in text.split(';').map(str::trim) {
        let (table, keys) = if let Some(rest) = after(statement, "create table ") {
            let body = rest.split_once('(').map_or("", |(_, body)| body);
            let body = body.rsplit_once(')').map_or(body, |(body, _)| body);
            (name_of(rest), parts(body).into_iter().filter_map(key_in).collect())
        } else if let Some(rest) = after(statement, "create unique index ").filter(|rest| !rest.contains(" where ")) {
            let Some((_, on)) = format!(" {rest}")
                .split_once(" on ")
                .map(|(_, on)| ((), on.to_string()))
            else {
                continue;
            };
            (
                name_of(after(&on, "only ").unwrap_or(&on)),
                columns(&on).into_iter().collect(),
            )
        } else if let Some(rest) = after(statement, "alter table ").filter(|rest| rest.contains(" unique")) {
            (name_of(rest), columns(rest).into_iter().collect::<Vec<_>>())
        } else {
            continue;
        };
        let keys = keys.into_iter().filter(|key| key.iter().any(|column| column != "id"));
        known.entry(table_key(&table)).or_default().extend(keys);
    }
}

impl UniqueKeys {
    pub fn refuse(&mut self, file: &str, tables: &[String], asked: &HashSet<String>) -> bool {
        let is_asked = |column: &String| words(column).iter().all(|word| word == "id" || asked.contains(word));
        let mut left: Vec<String> = tables.iter().map(|table| table_key(table)).collect();
        for place in if left.is_empty() { Vec::new() } else { places_of(file) } {
            let known = self.0.entry(place).or_insert_with_key(|place| keys_below(place));
            let mut keys = left.iter().filter_map(|table| known.get(table)).flatten();
            if keys.any(|key| key.iter().all(is_asked)) {
                return true;
            }
            left.retain(|table| !known.contains_key(table));
        }
        false
    }
}

fn models(text: &str) -> Vec<String> {
    let is_name = |letter: char| letter.is_alphanumeric() || letter == '_';
    let before = |sign: &str| -> Vec<String> {
        let found = text
            .match_indices(sign)
            .filter_map(|(at, _)| text[..at].rsplit(|letter| !is_name(letter)).next());
        found.filter(|name| !name.is_empty()).map(str::to_string).collect()
    };
    if text.contains("insert") {
        [
            before("::ActiveModel"),
            before("ActiveModel {"),
            before("::Entity::insert"),
        ]
        .concat()
    } else {
        Vec::new()
    }
}

pub fn made_tables(text: &str) -> Vec<String> {
    let models = models(text);
    let text = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let after = |sign: &str| text.split(sign).skip(1).map(str::to_string).collect::<Vec<_>>();
    let sql = after("insert into ").into_iter().map(|rest| name_of(&rest));
    let model = after("insert_into(").into_iter().filter_map(|rest| {
        let path = rest.split("::table").next()?;
        path.rsplit("::").next().map(str::to_string)
    });
    let found = sql
        .chain(model)
        .filter(|name| name.chars().all(|letter| letter.is_alphanumeric() || letter == '_'));
    found.chain(models).collect()
}

pub fn asked(name: &str, given: &[String], sql: Option<&str>) -> HashSet<String> {
    let sql = sql.map(str::to_ascii_lowercase);
    let condition = sql
        .as_deref()
        .and_then(|sql| sql.split_once("where "))
        .map_or("", |(_, condition)| condition);
    let texts = given.iter().map(String::as_str).chain([name, condition]);
    let names = texts.flat_map(|text| text.split(|letter: char| !letter.is_alphanumeric() && letter != '_'));
    names.flat_map(words).collect()
}

#[cfg(test)]
mod tests {
    use super::{Keys, asked, learn, made_tables};

    #[test]
    fn unique_keys_are_read_from_tables_indexes_and_later_changes() {
        let mut known = Keys::new();
        learn(
            "CREATE TABLE IF NOT EXISTS app.users (id BIGSERIAL PRIMARY KEY, -- the key, not unique\n\
             email VARCHAR(255) NOT NULL UNIQUE, name TEXT DEFAULT f(1, 2), CONSTRAINT one UNIQUE (team_id, name));\n\
             CREATE UNIQUE INDEX open_ones ON tickets (user_id) WHERE closed_at IS NULL;\n\
             CREATE UNIQUE INDEX labels_name ON ONLY public.labels USING btree (name);\n\
             ALTER TABLE \"teams\" ADD CONSTRAINT uk UNIQUE(slug);",
            &mut known,
        );
        let key = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert_eq!(known["user"], [key(&["email"]), key(&["team_id", "name"])]);
        assert_eq!(known["label"], [key(&["name"])]);
        assert_eq!(known["team"], [key(&["slug"])]);
        assert!(!known.contains_key("ticket"));
    }

    #[test]
    fn the_table_of_an_insert_and_the_words_of_a_lookup_are_found() {
        assert_eq!(
            made_tables("query(\"INSERT INTO\n app.users (a) VALUES (1)\")"),
            ["users"]
        );
        assert_eq!(made_tables("diesel::insert_into(schema::labels::table)"), ["labels"]);
        assert_eq!(
            made_tables("package_version::ActiveModel { id }.insert(db)"),
            ["package_version"]
        );
        let words = asked(
            "one",
            &["&body.email".into()],
            Some("SELECT phone FROM users WHERE team_id = $1"),
        );
        assert!(["email", "team", "id", "body"].iter().all(|word| words.contains(*word)));
        assert!(!words.contains("phone"));
    }
}
