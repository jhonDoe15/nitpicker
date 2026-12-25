//! What a call says by its names: what it does, and to which thing.
mod given;
mod nature;
pub mod view;

use crate::typescript::support::words::words;
use crate::wording::things::{names_transaction, of_path, table, things};
pub use crate::wording::verbs::Act;
use given::{Given, given};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::Span;
use view::{View, argument, literal, member_name, method, options, property, view};

/// How the thing of one call relates to that of another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Same,
    Different,
    /// At least one of the calls does not say.
    Unsaid,
}

#[derive(Clone, Debug)]
pub struct Called {
    /// As the message shows it: `db.customer.findFirst`.
    pub shown: String,
    pub act: Option<Act>,
    /// The name that says what the call does.
    pub name: String,
    thing: Option<String>,
    /// What the call is made on.
    store: String,
    given: Vec<Given>,
    /// Reads what is out of date, which a later run finds again.
    pub is_outdated: bool,
}

/// Calls that hand on the answer of the call they are made on.
const HANDING_ON: &[&str] = &["then", "catch", "finally", "exec", "lean", "toArray"];
/// Members of a function that call it.
const CALLING: &[&str] = &["call", "apply", "bind"];
const RUNS_SQL: &[&str] = &[
    "query",
    "execute",
    "exec",
    "run",
    "raw",
    "command",
    "prepare",
    "unsafe",
    "$queryRaw",
    "$executeRaw",
    "$queryRawUnsafe",
    "$executeRawUnsafe",
    "all",
    "get",
    "first",
    "one",
    "any",
    "none",
    "manyOrNone",
    "oneOrNone",
];
/// Calls whose argument is the table that the rest of the chain works on.
const NAMING_A_TABLE: &[&str] = &["collection", "from", "table", "into"];
const OUTDATED: &[&str] = &[
    "expired", "stale", "orphan", "unused", "outdated", "obsolete", "expires", "expiry",
];
const OLDER: &[&str] = &[
    "old", "older", "oldest", "previous", "stale", "expired", "outdated", "obsolete", "orphans",
];

/// The names of a callee from its root on, with the calls in it.
fn chain<'b>(callee: &'b Expression<'b>, names: &mut Vec<String>, calls: &mut Vec<(String, &'b CallExpression<'b>)>) {
    match view(callee) {
        View::Name(name) => names.push(name.name.to_string()),
        View::This => names.push("this".to_string()),
        View::Member(member) => {
            chain(member.object(), names, calls);
            let name = member_name(member).filter(|name| !CALLING.contains(name));
            names.extend(name.map(str::to_string));
        }
        View::Call(call) => {
            chain(&call.callee, names, calls);
            calls.push((names.last().cloned().unwrap_or_default(), call));
        }
        View::Other(_) => {}
    }
}

/// The request that an AWS client sends: `DeleteObject` of `client.send(new DeleteObjectCommand(..))`.
fn sent_command(call: &CallExpression) -> Option<String> {
    let Expression::NewExpression(made) = argument(call, 0)?.get_inner_expression() else {
        return None;
    };
    made.callee
        .get_identifier_reference()?
        .name
        .strip_suffix("Command")
        .map(str::to_string)
}

fn sql_of(call: &CallExpression) -> Option<String> {
    let first = argument(call, 0)?;
    let text = literal(first).or_else(|| literal(options(call).find_map(|given| property(given, "query"))?))?;
    Act::of_sql(&text).map(|_| text)
}

/// The table of `db.collection('hooks').insertOne(..)` and `db.select().from(hooks)`.
fn table_named(name: &str, call: &CallExpression) -> Option<String> {
    let first = argument(call, 0).filter(|_| NAMING_A_TABLE.contains(&name))?;
    match view(first) {
        View::Name(table) => things(&table.name).pop(),
        _ => things(&literal(first)?).pop(),
    }
}

/// The table of `db.insert(hooks)`.
fn table_given(name: &str, call: &CallExpression) -> Option<String> {
    let first = argument(call, 0).filter(|_| ["insert", "update", "delete"].contains(&name))?;
    match view(first) {
        View::Name(table) => things(&table.name).pop(),
        _ => None,
    }
}

/// How many calls at the start of a chain only build what the rest is called on: `createStore({ .. }).lookup(key)`.
fn built_only(calls: &[(String, &CallExpression)]) -> usize {
    let is_plain = calls
        .first()
        .is_some_and(|(_, call)| matches!(view(&call.callee), View::Name(_)));
    let goes_on = calls
        .get(1)
        .is_some_and(|(name, _)| !HANDING_ON.contains(&name.as_str()));
    usize::from(is_plain && goes_on)
}

fn method_of(call: &CallExpression) -> Option<String> {
    literal(options(call).find_map(|given| property(given, "method"))?)
}

fn has_word(text: &str, known: &[&str]) -> bool {
    words(text).iter().any(|word| known.iter().any(|one| one == word))
}

/// The name of a list says that its items are left over.
pub fn is_left_over(list: &str) -> bool {
    has_word(list, OLDER)
}

impl Called {
    /// A function that is handed to another one, such as `sessions.map(revokeSession)`.
    pub fn named(callee: &Expression) -> Called {
        let (mut names, mut calls) = (Vec::new(), Vec::new());
        chain(callee, &mut names, &mut calls);
        let name = names.last().cloned().unwrap_or_default();
        let thing = names.iter().rev().find_map(|name| things(name).pop());
        let store = names[..names.len().saturating_sub(1)].join(".");
        Called {
            shown: names.join("."),
            act: Act::of_name(&name),
            name,
            thing,
            store,
            given: Vec::new(),
            is_outdated: false,
        }
    }

    pub fn of<'b>(call: &'b CallExpression<'b>, text: &str) -> Called {
        let (mut names, mut calls) = (Vec::new(), Vec::new());
        chain(&call.callee, &mut names, &mut calls);
        let mut called = Called::named(&call.callee);
        calls.push((called.name.clone(), call));
        let sql = calls
            .iter()
            .filter(|(name, _)| RUNS_SQL.contains(&name.as_str()))
            .find_map(|(_, call)| sql_of(call));
        let made = built_only(&calls);
        let acts = calls[made..]
            .iter()
            .filter_map(|(name, _)| Some((name, Act::of_name(name)?)));
        let acts: Vec<(&String, Act)> = acts.collect();
        let told = acts.iter().find(|(_, act)| act.is_change()).or(acts.last());
        if let Some((name, act)) = told {
            called.act = Some(*act);
            called.name = (*name).clone();
            let end = names.iter().rposition(|one| one == *name).unwrap_or(names.len() - 1);
            called.shown = names[..=end].join(".");
            called.store = names[..end].join(".");
            called.thing = names[..=end].iter().rev().find_map(|name| things(name).pop());
        }
        if let Some(sql) = sql {
            called.act = Act::of_sql(&sql);
            called.thing = table(&sql).or(called.thing);
        } else if let Some(command) = sent_command(call).filter(|_| called.name == "send") {
            called.act = Act::of_name(&command);
            called.thing = things(&command).pop();
            called.shown = format!("{command}Command");
            called.name = command;
        } else if let Some(method) = method_of(call).filter(|_| !called.act.is_some_and(Act::is_change)) {
            called.act = Act::of_method(&method);
        }
        let named = calls.iter().find_map(|(name, call)| table_named(name, call));
        called.thing = named
            .or(called.thing)
            .or_else(|| calls.iter().find_map(|(name, call)| table_given(name, call)));
        called.thing = called.thing.or_else(|| {
            let table = options(call).find_map(|given| property(given, "table").or(property(given, "collection")));
            table
                .and_then(literal)
                .and_then(|table| things(&table).pop())
                .or_else(|| {
                    let path = calls.iter().find_map(|(_, call)| literal(argument(call, 0)?))?;
                    of_path(&path)
                })
        });
        if called.is_of_language() {
            called.act = None;
        }
        let part =
            |at: Span| text[(at.start - call.span.start) as usize..(at.end - call.span.start) as usize].to_string();
        called.given = calls.iter().flat_map(|(_, call)| given(call, part)).collect();
        called.is_outdated = has_word(text, OUTDATED);
        called
    }

    pub fn relation(&self, other: &Called) -> Relation {
        match (&self.thing, &other.thing) {
            (Some(one), Some(two)) if one == two => Relation::Same,
            (Some(_), Some(_)) => Relation::Different,
            _ => Relation::Unsaid,
        }
    }

    /// The first name of what the call is made on: `db` of `this.db.user.delete`.
    pub fn holder(&self) -> Option<&str> {
        let shown = self.shown.strip_prefix("this.").unwrap_or(&self.shown);
        shown.split_once('.').map(|(holder, _)| holder)
    }

    /// The call is also given the members of this object.
    pub fn also_given(&mut self, object: &Expression, text: impl Fn(Span) -> String) {
        self.given.extend(given::of_value(object, text));
    }

    pub fn is_same_store(&self, other: &Called) -> bool {
        !self.store.is_empty() && self.store != "this" && self.store == other.store
    }

    pub fn has_thing(&self) -> bool {
        self.thing.is_some()
    }

    /// The name stands for another thing: `existingArtifact` for a call that makes a transaction.
    pub fn is_other_than(&self, name: &str) -> bool {
        let known = things(name);
        let is_other = |thing: &String| !known.contains(thing);
        !known.is_empty()
            && self
                .thing
                .as_ref()
                .map_or_else(|| names_transaction(&self.name), is_other)
    }

    pub fn root(&self) -> &str {
        self.shown.split('.').next().unwrap_or_default()
    }

    pub fn words(&self) -> Vec<String> {
        words(&self.name)
    }

    pub fn first_word(&self) -> String {
        self.words().into_iter().next().unwrap_or_default()
    }
}

/// The method hands on the answer of the call it is made on.
pub fn hands_on(name: &str) -> bool {
    HANDING_ON.contains(&name)
}

/// The call that starts a promise: `find()` of `find().then(..).catch(..)`.
pub fn started<'b>(expression: &'b Expression<'b>) -> Option<&'b CallExpression<'b>> {
    let View::Call(call) = view(expression) else {
        return None;
    };
    match method(call) {
        Some((object, name)) if HANDING_ON.contains(&name) => started(object),
        _ => Some(call),
    }
}
