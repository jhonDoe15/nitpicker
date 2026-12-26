//! The functions a rule can call by name.
mod items;
mod maps;
mod nodes;
mod numbers;
mod sequences;
mod text;

use super::super::eval::{Focus, Machine};
use super::super::facts;
use super::super::value::{Env, Item, Seq};
use std::sync::Arc;

/// Rounding as XPath rounds: half way goes up.
fn half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn no_text() -> Arc<str> {
    thread_local! {
        static EMPTY: Arc<str> = Arc::from("");
    }
    EMPTY.with(Arc::clone)
}

/// One call of a function by its name.
struct Call<'c, 'a, 't> {
    machine: &'c Machine<'a, 't>,
    name: &'c str,
    arguments: &'c [Seq],
    focus: &'c Focus<'c>,
}

impl Machine<'_, '_> {
    pub fn call(&self, name: &str, arguments: &[Seq], focus: &Focus, env: &mut Env) -> Seq {
        if let Some(answer) = facts::call(self, name, arguments, focus) {
            return answer;
        }
        let call = Call {
            machine: self,
            name,
            arguments,
            focus,
        };
        call.on_nodes()
            .or_else(|| call.on_text())
            .or_else(|| call.on_sequences())
            .or_else(|| call.on_numbers())
            .or_else(|| call.on_maps())
            .or_else(|| call.on_each_item(env))
            .unwrap_or_else(|| self.fail(|| format!("function {name} with {} arguments is not known", arguments.len())))
    }
}

impl Call<'_, '_, '_> {
    /// The name with the number of arguments, which tells functions of one name apart.
    fn key(&self) -> (&str, usize) {
        (self.name, self.arguments.len())
    }

    fn own(&self) -> Seq {
        self.focus.item.map_or(Seq::Empty, |item| Seq::One(item.clone()))
    }

    /// The first argument, or the item in focus for a call without arguments.
    fn argument_or_own(&self) -> Seq {
        self.arguments.first().cloned().unwrap_or_else(|| self.own())
    }

    /// The first item of an argument.
    fn first(&self, at: usize) -> Option<&Item> {
        self.arguments[at].items().first()
    }

    fn atoms(&self, at: usize) -> Vec<Item> {
        self.machine.atoms(&self.arguments[at])
    }

    /// The first atomic value of an argument.
    fn atom(&self, at: usize) -> Option<Item> {
        self.atoms(at).into_iter().next()
    }

    fn number(&self, at: usize, fallback: i64) -> f64 {
        self.machine.number_of(self.first(at).unwrap_or(&Item::Whole(fallback)))
    }

    fn text(&self, at: usize) -> Arc<str> {
        match self.arguments.get(at) {
            Some(argument) if argument.len() > 1 => {
                let name = self.name;
                self.machine
                    .fail(|| format!("a sequence of more than one item as argument {} of {name}()", at + 1));
                no_text()
            }
            Some(argument) => self.machine.words(argument),
            None => no_text(),
        }
    }

    /// The first argument as text, or the item in focus for a call without arguments.
    fn subject(&self) -> Arc<str> {
        if self.arguments.is_empty() {
            self.machine.words(&self.own())
        } else {
            self.text(0)
        }
    }

    /// What the second and the third argument select, a start and a length: tells whether the place `at`, counted
    /// from 0, is in it.
    fn window(&self) -> impl Fn(usize) -> bool + use<> {
        let start = half_up(self.number(1, 1));
        let has_length = self.arguments.len() > 2;
        let end = if has_length {
            start + half_up(self.number(2, 0))
        } else {
            f64::INFINITY
        };
        move |at| (start..end).contains(&(at as f64 + 1.0))
    }
}
