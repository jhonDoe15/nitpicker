use crate::rust::rules::crates::dependency;
use crate::rust::rules::per_item::queries::{Library, behind_locals, connection, library};
use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::support::{View, arguments, callee, declaration, receiver};
use crate::wording::things::things;
use crate::wording::verbs::Act;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Store {
    Sqlx,
    Postgres,
    Rusqlite,
    Diesel,
    SeaOrm,
}

const RUSQLITE: &[&str] = &[
    "execute",
    "query_row",
    "query_row_and_then",
    "query_map",
    "query_one",
    "exists",
];
const SEA_ORM: &[&str] = &[
    "one",
    "all",
    "count",
    "exec",
    "exec_with_returning",
    "exec_without_returning",
    "insert",
    "update",
    "delete",
    "save",
];
const DIESEL_WRITES: &[(&str, Act)] = &[
    ("insert_into", Act::Make),
    ("insert_or_ignore_into", Act::Make),
    ("replace_into", Act::Store),
    ("update", Act::Patch),
    ("delete", Act::Remove),
];

impl Store {
    pub fn speaks_sql(self) -> bool {
        matches!(self, Store::Sqlx | Store::Postgres | Store::Rusqlite)
    }

    pub fn may_block(self) -> bool {
        matches!(self, Store::Rusqlite | Store::Diesel | Store::Postgres)
    }
}

fn is_rusqlite(view: &View, call: u32, name: &str) -> bool {
    let on = receiver(view, call).filter(|_| RUSQLITE.contains(&name));
    on.is_some_and(|on| {
        let own = arguments(view, call)
            .first()
            .is_some_and(|given| is_statement(view.text(*given)));
        let is_prepared = || view.text(on).contains("stmt") || view.text(on).contains("statement");
        dependency(view, "rusqlite").is_some() && (own || connection(view, on) || is_prepared())
    })
}

fn is_statement(text: &str) -> bool {
    text.trim_start_matches(['&', 'r', '#']).starts_with('"')
}

fn is_sea_orm(view: &View, call: u32, name: &str) -> bool {
    SEA_ORM.contains(&name)
        && arguments(view, call).len() == 1
        && receiver(view, call).is_some()
        && (dependency(view, "sea-orm").is_some() || model_call(view, call).is_some())
}

pub fn store_of(view: &View, call: u32) -> Option<Store> {
    let name = callee(view, call)?;
    match library(view, call) {
        Some(Library::Sqlx) => return Some(Store::Sqlx),
        Some(Library::Diesel) => return Some(Store::Diesel),
        Some(Library::Postgres) => return Some(Store::Postgres),
        None => {}
    }
    if is_rusqlite(view, call, name) {
        return Some(Store::Rusqlite);
    }
    is_sea_orm(view, call, name).then_some(Store::SeaOrm)
}

fn model_call(view: &View, call: u32) -> Option<(u32, &'static str)> {
    chain(view, call)
        .into_iter()
        .filter(|link| view.kind(*link) == "call_expression")
        .find_map(|link| {
            let names = [
                "find",
                "find_by_id",
                "insert",
                "insert_many",
                "update",
                "update_many",
                "delete",
            ];
            let more = ["delete_many", "delete_by_id"];
            let name = callee(view, link)?;
            let known = names.into_iter().chain(more).find(|one| *one == name)?;
            receiver(view, link).is_none().then_some((link, known))
        })
}

pub fn act_of_model(view: &View, call: u32) -> Option<Act> {
    let links = behind_locals(view, call);
    let written = links
        .iter()
        .filter(|link| view.kind(**link) == "call_expression")
        .find_map(|link| {
            let name = callee(view, *link)?;
            let is_path = receiver(view, *link).is_none();
            DIESEL_WRITES
                .iter()
                .find(|(known, _)| *known == name && is_path)
                .map(|(_, act)| *act)
        });
    match store_of(view, call)? {
        Store::Diesel => Some(written.unwrap_or(Act::Read)),
        Store::SeaOrm => match model_call(view, call) {
            Some((_, name)) => Act::of_name(name),
            None => callee(view, call).and_then(Act::of_name),
        },
        _ => None,
    }
}

fn model_in(path: &str) -> Option<&str> {
    let mut parts: Vec<&str> = path.trim_end_matches("::").split("::").collect();
    while parts
        .last()
        .is_some_and(|part| ["Entity", "ActiveModel", "Model", "table", "Column"].contains(part))
    {
        parts.pop();
    }
    parts.last().copied()
}

fn last_name(path: &str) -> Option<String> {
    model_in(path).and_then(|part| things(part).pop())
}

pub fn model_table(view: &View, call: u32) -> Option<String> {
    match store_of(view, call)? {
        Store::Diesel => {
            let text = behind_locals(view, call).into_iter().map(|link| view.text(link));
            let text = text.filter(|text| text.contains("::table")).next_back()?;
            let path = text.split("::table").next()?;
            let name = path
                .rsplit(|letter: char| !letter.is_alphanumeric() && letter != '_')
                .next()?;
            Some(name.to_string())
        }
        Store::SeaOrm => {
            let (link, _) = model_call(view, call)?;
            let path = view.text(view.field(link, "function")?);
            last_name(path.rsplit_once("::")?.0)
        }
        _ => None,
    }
}

pub fn inserted_table(view: &View, call: u32) -> Option<String> {
    if store_of(view, call)? != Store::SeaOrm {
        return None;
    }
    let through_entity = || {
        let (link, _) = model_call(view, call)?;
        model_in(view.text(view.field(link, "function")?).rsplit_once("::")?.0)
    };
    through_entity()
        .or_else(|| model_path(view, call).and_then(model_in))
        .map(str::to_string)
}

fn model_path<'f>(view: &View<'f>, call: u32) -> Option<&'f str> {
    let on = receiver(view, call)?;
    let base = *chain(view, on).last()?;
    let holder = declaration(view, base, view.text(base)).filter(|_| view.kind(base) == "identifier");
    let value = holder.and_then(|holder| view.field(holder, "value")).unwrap_or(base);
    let head = view.text(value).split(['{', '(']).next()?.trim();
    let is_model = head.ends_with("::ActiveModel") || head.ends_with("ActiveModel");
    is_model.then(|| head.trim_end_matches("ActiveModel").trim_end_matches("::"))
}

pub fn made_model(view: &View, call: u32) -> Option<String> {
    model_path(view, call).and_then(last_name)
}

fn plain(sql: &str) -> &str {
    sql.trim_start_matches(|letter: char| letter.is_whitespace() || letter == '\\' || letter == '(')
}

pub fn first_word(sql: &str) -> Option<String> {
    let word = plain(sql).split(|letter: char| !letter.is_ascii_alphabetic()).next()?;
    (!word.is_empty()).then(|| word.to_ascii_uppercase())
}

pub fn act_of_sql(sql: &str) -> Option<Act> {
    Act::of_sql(plain(sql))
}

pub fn table_of(sql: &str) -> Option<String> {
    let mut words = sql
        .split(|found: char| found.is_whitespace() || "`\"'()\\;,".contains(found))
        .filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        if ["FROM", "INTO", "UPDATE", "TABLE"].contains(&word.to_ascii_uppercase().as_str()) {
            return words
                .next()
                .map(|name| name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase());
        }
    }
    None
}
