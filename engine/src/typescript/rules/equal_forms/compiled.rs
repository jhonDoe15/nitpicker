//! The table of equal forms for TypeScript, compiled once: the pattern of each slower form, and the methods its
//! cheaper form calls, which the project's library must declare.
use super::conditions::Condition;
use crate::custom::language::typescript::compile;
use crate::custom::typescript::pattern::{Compare, Env, Meta, meta};
use crate::equal_forms::{Pair, TYPESCRIPT, read};
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::repeated_work::is_global;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value, View};
use std::sync::LazyLock;

/// What a method of the cheaper form is called on: a part of the slower form, or a global such as `Object`.
pub enum Owner {
    Hole(String),
    Global(String),
}

pub struct Entry {
    pub pair: &'static Pair<Condition>,
    /// The method the slower form calls last or the place it reads, by which a node finds the entries it can match.
    last: String,
    slow: (View, u32),
    globals: Vec<String>,
    pub needs: Vec<(Owner, String)>,
}

static PAIRS: LazyLock<Vec<Pair<Condition>>> = LazyLock::new(|| read(TYPESCRIPT).expect("typescript.json is valid"));
static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let forms = PAIRS.iter().flat_map(|pair| pair.forms.iter().map(move |form| (pair, form)));
    forms
        .map(|(pair, form)| {
            Entry::of(pair, &form.slow, &form.fast).unwrap_or_else(|problem| panic!("{}: {problem}", pair.id))
        })
        .collect()
});

fn last_step(node: Node) -> Option<String> {
    let step = unwrapped(node);
    if step.is("MemberExpression") {
        let place = step.node("property").filter(|_| step.flag("computed"))?;
        return match place.get("value") {
            Value::Number(number) if place.is("Literal") => Some(format!("[{number}]")),
            _ => None,
        };
    }
    member_name(called_member(step).filter(|_| step.is("CallExpression"))?)
}

/// The names of a pattern that are neither holes nor properties: globals.
fn globals(root: Node) -> Vec<String> {
    let objects = root
        .descendants()
        .into_iter()
        .filter(|node| node.is("MemberExpression"))
        .filter_map(|member| member.node("object"));
    objects
        .filter(|object| object.is("Identifier") && meta(*object).is_none())
        .filter_map(|object| object.name().map(|name| name.into_owned()))
        .collect()
}

fn needed(call: Node) -> Option<(Owner, String)> {
    let member = called_member(call)?;
    let (object, method) = (unwrapped(member.node("object")?), member_name(member)?);
    let owner = match meta(object) {
        Some(Meta::One(name) | Meta::Many(name)) => Owner::Hole(name.to_string()),
        None => Owner::Global(object.name()?.into_owned()),
    };
    Some((owner, method))
}

impl Entry {
    fn of(pair: &'static Pair<Condition>, slow: &str, fast: &str) -> Result<Entry, String> {
        let slow = compile(slow, true)?;
        let (fast, fast_root) = compile(fast, true)?;
        let root = slow.0.at(slow.1);
        let last = last_step(root).ok_or("the slower form must end in a method call or in the place of an element")?;
        let globals = globals(root);
        let calls = fast.at(fast_root).descendants().into_iter().filter(|node| node.is("CallExpression"));
        let needs = calls.filter_map(needed).collect();
        Ok(Entry { pair, last, slow, globals, needs })
    }

    /// The parts of the node that fill the holes, when the node is written in the slower form.
    pub fn matched(&self, scopes: &Scopes, node: Node) -> Option<Env<'_>> {
        let mut env = Env::new();
        let root = self.slow.0.at(self.slow.1);
        if !Compare.node(root, node, &mut env) {
            return None;
        }
        let shadowed = node.subtree().any(|name| {
            name.is("Identifier")
                && self.globals.iter().any(|global| name.name().as_deref() == Some(global.as_str()))
                && !is_global(scopes, name)
        });
        (!shadowed).then_some(env)
    }
}

pub fn entries_of<'n>(rule: &'n str, node: Node<'n>) -> impl Iterator<Item = &'static Entry> + 'n {
    let last = last_step(node);
    ENTRIES.iter().filter(move |entry| entry.pair.rule == rule && last.as_deref() == Some(entry.last.as_str()))
}

#[cfg(test)]
pub fn all() -> &'static [Entry] {
    &ENTRIES
}
