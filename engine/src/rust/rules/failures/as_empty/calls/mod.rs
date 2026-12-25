pub mod fate;
pub mod kinds;
mod stores;
mod telling;

use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::sql::literal_of;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use crate::wording::things::{self, things};
use crate::wording::verbs::Act;
use crate::wording::words;
pub use stores::{Store, inserted_table, store_of};
use telling::telling;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Same,
    Different,
    Unsaid,
}

#[derive(Clone, Debug)]
pub struct Called {
    pub call: u32,
    pub act: Option<Act>,
    pub name: String,
    pub on: String,
    pub sql: Option<String>,
    pub store: Option<Store>,
    pub table: Option<String>,
    pub thing: Option<String>,
    pub given: Vec<String>,
}

fn bare(text: &str) -> String {
    let text = text.split_whitespace().collect::<String>();
    text.trim_start_matches(['&', '*'])
        .trim_end_matches(".clone()")
        .to_string()
}

fn holder(view: &View, call: u32) -> String {
    let path = || {
        let function = view.field(call, "function")?;
        let function = view.field(function, "function").unwrap_or(function);
        view.field(function, "path").map(|path| view.text(path))
    };
    let on = receiver(view, call)
        .map(|on| view.text(on))
        .or_else(path)
        .unwrap_or_default();
    let on: String = on.split_whitespace().collect();
    on.split('<').next().unwrap_or_default().to_string()
}

fn thing_of_holder(on: &str) -> Option<String> {
    let mut parts = on
        .split("::")
        .flat_map(|part| part.split('.'))
        .filter(|part| !part.contains('('));
    let model = |part: &&str| !["Entity", "ActiveModel", "Model", "table", "Column", "self"].contains(part);
    let parts: Vec<&str> = parts.by_ref().filter(model).collect();
    parts.last().and_then(|part| things(part).pop())
}

impl Called {
    pub fn of(view: &View, value: u32) -> Option<Called> {
        let outer = std::iter::successors(Some(value), |at| match view.kind(*at) {
            "parenthesized_expression" | "reference_expression" => view.children(*at).last().copied(),
            _ => None,
        });
        let value = outer.last()?;
        if view.kind(value) != "call_expression" {
            return None;
        }
        let store = store_of(view, value);
        let sql = store.filter(|store| store.speaks_sql()).and_then(|_| {
            let on = receiver(view, value)?;
            let own = arguments(view, value)
                .first()
                .and_then(|given| literal_of(view, *given));
            own.filter(|text| Act::of_sql(text).is_some())
                .or_else(|| literal_of(view, on))
        });
        let told = telling(view, value);
        let call = told.unwrap_or(value);
        let name = callee(view, call).unwrap_or_default().to_string();
        let on = holder(view, call);
        let act = match (&sql, store) {
            (Some(sql), _) => stores::act_of_sql(sql),
            (None, Some(store)) if store.speaks_sql() => None,
            _ => stores::act_of_model(view, value).or_else(|| Act::of_name(&name)),
        };
        let links = chain(view, value)
            .into_iter()
            .filter(|link| view.kind(*link) == "call_expression");
        let given = links
            .flat_map(|link| arguments(view, link))
            .map(|given| bare(view.text(given)))
            .collect();
        let table = sql
            .as_deref()
            .and_then(stores::table_of)
            .or_else(|| stores::model_table(view, value));
        let named = things(&name)
            .pop()
            .or_else(|| stores::made_model(view, call))
            .or_else(|| thing_of_holder(&on));
        let of_model = || table.clone().filter(|_| sql.is_none());
        let thing = sql.as_deref().and_then(things::table).or_else(of_model).or(named);
        Some(Called {
            call: value,
            act,
            name,
            on,
            sql,
            store,
            table,
            thing,
            given,
        })
    }

    pub fn first_word(&self) -> String {
        words(&self.name).into_iter().next().unwrap_or_default()
    }

    pub fn is_query(&self) -> bool {
        self.store.is_some()
    }

    pub fn shown(&self) -> String {
        match self.sql.as_deref().and_then(|sql| stores::first_word(sql)) {
            Some(verb) => format!("the `{verb}`"),
            None if self.on.is_empty() => format!("`{}`", self.name),
            None if self.on.contains("::") || self.on.starts_with(char::is_uppercase) => {
                format!("`{}::{}`", self.on, self.name)
            }
            None => format!("`{}.{}`", self.on, self.name),
        }
    }

    pub fn relation(&self, other: &Called) -> Relation {
        if let (Some(one), Some(two)) = (&self.table, &other.table) {
            return if one == two {
                Relation::Same
            } else {
                Relation::Different
            };
        }
        let is_verb_only = things(&self.name).is_empty() || things(&other.name).is_empty();
        if is_verb_only && self.on == other.on && self.on.starts_with(char::is_uppercase) {
            return Relation::Same;
        }
        match (&self.thing, &other.thing) {
            (Some(one), Some(two)) if one == two => Relation::Same,
            (Some(_), Some(_)) => Relation::Different,
            _ => Relation::Unsaid,
        }
    }

    pub fn is_same_store(&self, other: &Called) -> bool {
        !self.on.is_empty() && self.on != "self" && self.on == other.on
    }
}
