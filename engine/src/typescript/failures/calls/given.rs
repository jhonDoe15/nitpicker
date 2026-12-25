//! The values that a call is given, by their text, and what they are called in it.
use super::view::literal;
use crate::typescript::support::words::words;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};

#[derive(Clone, Debug)]
pub struct Given {
    /// The member of an object, or `None` for an argument of its own.
    pub name: Option<String>,
    pub text: String,
    /// It stands in the condition of a query, where any member can be asked for.
    pub is_condition: bool,
}

const CONDITIONS: &[&str] = &["where", "filter", "query", "match", "criteria"];

fn members(object: &ObjectExpression, text: &impl Fn(Span) -> String, found: &mut Vec<Given>) {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let name = property
            .key
            .static_name()
            .and_then(|name| name.as_str().map(str::to_string));
        let from = found.len();
        let is_condition = name.as_deref().is_some_and(|name| CONDITIONS.contains(&name));
        collect(name, &property.value, text, found);
        found[from..]
            .iter_mut()
            .for_each(|one| one.is_condition |= is_condition);
    }
}

fn collect(name: Option<String>, value: &Expression, text: &impl Fn(Span) -> String, found: &mut Vec<Given>) {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => members(object, text, found),
        Expression::NewExpression(made) => {
            made.arguments
                .iter()
                .filter_map(Argument::as_expression)
                .for_each(|one| collect(None, one, text, found));
        }
        value => {
            let is_plain = matches!(value, Expression::StringLiteral(_));
            let text = literal(value)
                .filter(|_| is_plain)
                .unwrap_or_else(|| text(value.span()));
            found.push(Given {
                name,
                text,
                is_condition: false,
            });
        }
    }
}

/// `text` gives the source of a place in the call.
pub fn given(call: &CallExpression, text: impl Fn(Span) -> String) -> Vec<Given> {
    let mut found = Vec::new();
    call.arguments
        .iter()
        .filter_map(Argument::as_expression)
        .for_each(|one| collect(None, one, &text, &mut found));
    found
}

pub fn of_value(value: &Expression, text: impl Fn(Span) -> String) -> Vec<Given> {
    let mut found = Vec::new();
    collect(None, value, &text, &mut found);
    found
}

const KEYS: &[&str] = &["name", "ref", "tag", "slug"];

/// The member is the key of the thing itself, as `RoleName` is for `CreateRole`, unlike `serviceName` for a trigger.
fn is_own_key(name: &str, about: &[String]) -> bool {
    let words = words(name);
    let Some((last, before)) = words.split_last() else {
        return false;
    };
    let is_known = |word: &String| KEYS.contains(&word.as_str()) || about.contains(word);
    KEYS.contains(&last.as_str()) && before.iter().all(is_known)
}

fn last_word(name: &str) -> String {
    words(name).pop().unwrap_or_default()
}

/// Both say the same key, also with a prefix before it: `refs/${ref}` for `ref`.
fn is_same_key(read: &str, made: &str) -> bool {
    let (read, made) = (read.trim_matches('`'), made.trim_matches('`'));
    !read.is_empty() && (read == made || made.contains(&format!("${{{read}}}")) || made.ends_with(&format!("/{read}")))
}

/// How a read finds what it is asked for.
#[derive(Clone, Copy, PartialEq)]
pub enum Lookup {
    /// `repos.get(name)`: what it is given can only be the key.
    ByKey,
    /// `getLabel({ name })`: a member may be the key.
    ByMember,
    Other,
}

/// The thing is made under the key it was looked up by, so a second one is refused. `about` holds the words of the
/// call that makes it.
pub fn has_same_key(read: &[Given], lookup: Lookup, made: &[Given], about: &[String]) -> bool {
    made.iter().any(|made| {
        let name = made.name.as_deref().unwrap_or_default();
        let mut same = read.iter().filter(|read| is_same_key(&read.text, &made.text));
        match last_word(name).as_str() {
            "id" => ["id", "_id", "Id", "ID"].contains(&name) && same.any(|read| read.text == made.text),
            "path" => same.any(|read| read.name.as_deref() == Some("path")),
            _ if is_own_key(name, about) => same.any(|read| {
                let is_key = read.name.as_deref().is_some_and(|name| is_own_key(name, about));
                let is_asked = match lookup {
                    Lookup::ByKey => true,
                    Lookup::ByMember => is_key || (read.name.is_none() && name == "Name"),
                    Lookup::Other => read.name.as_deref() == Some("Name"),
                };
                is_asked && !read.is_condition
            }),
            _ => false,
        }
    })
}
