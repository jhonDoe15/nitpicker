//! Arithmetic on numbers that were read from a row.
use super::Machine;
use crate::typescript::lost_updates::ir::{Kind, Node};
use crate::typescript::lost_updates::names;
use crate::typescript::lost_updates::value::rows::Change;
use crate::typescript::lost_updates::value::{Derived, Old, Value};
use std::rc::Rc;

/// A value made of itself over and over would grow without end.
const MAX_PARTS: usize = 64;

impl Machine<'_> {
    /// The old numbers a value is made of.
    pub fn parts(&self, value: &Value) -> Option<Derived> {
        match value {
            Value::Derived(derived) => Some((**derived).clone()),
            Value::Field(row, column, shown) => Some(Derived {
                parts: vec![Rc::new(Old {
                    row: *row,
                    column: column.to_string(),
                    shown: shown.to_string(),
                    summed: false,
                    down: false,
                })],
                ..Derived::default()
            }),
            _ => None,
        }
    }

    pub fn derived(derived: Derived) -> Value {
        Value::Derived(Rc::new(derived))
    }

    /// Where the finding stands when this value is written. A weak place gives way to a later one.
    pub fn placed(&mut self, value: Value, at: u32, weak: bool) -> Value {
        let Value::Derived(derived) = &value else {
            return value;
        };
        if derived.place.is_some_and(|(_, _, weak)| !weak) || !derived.parts.iter().any(|part| part.summed) {
            return value;
        }
        let mut next = self.parts(&value).unwrap_or_default();
        next.place = Some((self.file, at, weak));
        Self::derived(next)
    }

    pub fn kept(&mut self, value: Value) -> Value {
        match &value {
            Value::Derived(derived) if derived.place.is_some_and(|(_, _, weak)| weak) => {
                let mut next = self.parts(&value).unwrap_or_default();
                next.place = next.place.map(|(file, at, _)| (file, at, false));
                Self::derived(next)
            }
            _ => value,
        }
    }

    pub fn either(&mut self, left: Value, right: Value) -> Value {
        match (self.parts(&left), self.parts(&right)) {
            (Some(mut found), Some(other)) => {
                let same = |part: &Rc<Old>, known: &Vec<Rc<Old>>| {
                    let found =
                        |old: &Rc<Old>| old.row == part.row && old.column == part.column && old.summed >= part.summed;
                    known.iter().any(found)
                };
                for part in other.parts {
                    if found.parts.len() < MAX_PARTS && !same(&part, &found.parts) {
                        found.parts.push(part);
                    }
                }
                found.place = found.place.or(other.place);
                found.clamped |= other.clamped;
                found.averaged |= other.averaged;
                Self::derived(found)
            }
            (Some(_), None) => left,
            (None, Some(_)) => right,
            (None, None) => match left {
                Value::Unknown | Value::Number(_) | Value::Bool(_) => right,
                _ => left,
            },
        }
    }

    fn summed(&mut self, operator: &str, left: Value, right: Value) -> Value {
        let is_text = |value: &Value| matches!(value, Value::Text(_) | Value::Sql(..));
        if is_text(&left) || is_text(&right) {
            return Value::Unknown;
        }
        let (old_left, old_right) = (self.parts(&left), self.parts(&right));
        if old_left.is_none() && old_right.is_none() {
            return Value::Unknown;
        }
        let is_switch = operator == "-" && matches!(left, Value::Number(one) if one == 1.0);
        let shares = old_left.as_ref().zip(old_right.as_ref()).is_some_and(|(left, right)| {
            left.parts.iter().any(|part| {
                right
                    .parts
                    .iter()
                    .any(|other| other.row == part.row && other.column == part.column)
            })
        });
        let numeric = operator == "-"
            || [&old_left, &old_right].into_iter().flatten().any(|old| {
                old.parts
                    .iter()
                    .any(|part| self.rows[part.row].limited.contains(&part.column))
            })
            || matches!(left, Value::Number(_) | Value::Derived(_))
            || matches!(right, Value::Number(_) | Value::Derived(_))
            || [&old_left, &old_right].into_iter().flatten().any(|old| {
                old.parts
                    .iter()
                    .any(|part| names::is_number(&part.column) || self.project.settings.numbers.contains(&part.column))
            });
        let mut found = Derived::default();
        for (old, is_right) in [(old_left, false), (old_right, true)] {
            let Some(old) = old else { continue };
            found.clamped |= old.clamped;
            found.averaged |= old.averaged;
            found.place = found.place.or(old.place);
            for part in old.parts {
                let summed = part.summed || (numeric && !is_switch && !shares);
                let down = part.down || (operator == "-" && !is_right);
                let known = |other: &Rc<Old>| {
                    (other.row, &other.column, other.summed, other.down) == (part.row, &part.column, summed, down)
                };
                if found.parts.len() >= MAX_PARTS || found.parts.iter().any(known) {
                    continue;
                }
                found.parts.push(Rc::new(Old {
                    row: part.row,
                    column: part.column.clone(),
                    shown: part.shown.clone(),
                    summed,
                    down,
                }));
            }
        }
        Self::derived(found)
    }

    pub fn binary(&mut self, operator: &str, left: Value, right: Value) -> Value {
        match operator {
            "+" | "-" => self.summed(operator, left, right),
            "*" | "/" => {
                let old_left = self.parts(&left);
                let is_sum = |old: &Option<Derived>| old.as_ref().is_some_and(|old| old.parts.iter().any(|p| p.summed));
                let averaged = operator == "/" && is_sum(&old_left);
                let joined = self.either(left, right);
                match self.parts(&joined) {
                    Some(mut found) => {
                        found.averaged |= averaged;
                        Self::derived(found)
                    }
                    None => Value::Unknown,
                }
            }
            "<" | "<=" | ">" | ">=" => {
                for side in [left, right] {
                    for part in self.parts(&side).map(|old| old.parts).unwrap_or_default() {
                        if !part.summed {
                            self.rows[part.row].limited.insert(part.column.clone());
                        }
                    }
                }
                Value::Unknown
            }
            _ => Value::Unknown,
        }
    }

    fn combined(&mut self, operator: &str, old: Value, value: Value) -> Value {
        match operator {
            "=" => value,
            "+=" | "-=" | "*=" | "/=" => self.binary(&operator[..1], old, value),
            _ => self.either(old, value),
        }
    }

    pub fn assign(&mut self, at: u32, target: &Node, operator: &str, value: Value) -> Value {
        match &target.kind {
            Kind::Name(name) => {
                let old = self.lookup(name);
                let next = self.combined(operator, old, value);
                self.assign_name(name, next.clone());
                next
            }
            Kind::Member(object, name) => {
                let owner = self.eval(object);
                let Some(row) = self.as_row(&owner) else {
                    return value;
                };
                let old = self.member(owner, name, object);
                let is_list = matches!(value, Value::List(_) | Value::Rows(_));
                let next = self.combined(operator, old, value);
                let next = match self.site {
                    Some(_) => next,
                    None => self.placed(next, at, false),
                };
                let file = self.file;
                let known = self.rows[row].changes.get(name).map(|change| (change.file, change.at));
                let (file, at) = self.site.or(known).unwrap_or((file, at));
                self.rows[row].replaced_list |= is_list && operator == "=";
                let change = Change {
                    value: next.clone(),
                    file,
                    at,
                };
                self.rows[row].changes.insert(name.clone(), change);
                next
            }
            _ => value,
        }
    }
}
