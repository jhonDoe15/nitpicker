//! Functions as values, look-ups in maps and arrays, and variables.
use super::super::parse::{Expr, Key, Lambda};
use super::super::value::{Bound, Env, Function, Item, Later, Seq};
use super::{Focus, Machine, NOWHERE};
use std::sync::{Arc, OnceLock};

impl Machine<'_, '_> {
    pub fn lookup(&self, base: &Seq, key: &Key, focus: &Focus, env: &mut Env) -> Seq {
        let keys: Option<Vec<Item>> = match key {
            Key::Name(name) => Some(vec![Item::Text(name.0.clone())]),
            Key::Whole(whole) => Some(vec![Item::Whole(*whole)]),
            Key::All => None,
            Key::Computed(inner) => Some(self.atoms(&self.eval(inner, focus, env))),
        };
        let mut out = Vec::new();
        for item in base.items() {
            if let Some(keys) = &keys {
                for found in keys.iter().filter_map(|key| self.member(item, key)) {
                    out.extend_from_slice(found.items());
                }
                continue;
            }
            match item {
                Item::Map(entries) => entries
                    .iter()
                    .for_each(|(_, value)| out.extend_from_slice(value.items())),
                Item::Array(members) => members.iter().for_each(|member| out.extend_from_slice(member.items())),
                _ => {}
            }
        }
        Seq::from(out)
    }

    /// The value a map keeps for a key, or the member of an array at a place, which is counted from 1.
    fn member<'i>(&self, holder: &'i Item, key: &Item) -> Option<&'i Seq> {
        match holder {
            Item::Map(entries) => {
                let (_, value) = entries.iter().find(|(known, _)| self.same(known, key))?;
                Some(value)
            }
            Item::Array(members) => members.get((self.number_of(key) as usize).checked_sub(1)?),
            _ => None,
        }
    }

    /// Calls a function, or a map or an array, which are functions from their keys to their values.
    pub fn apply(&self, function: &Item, arguments: Vec<Seq>, env: &mut Env) -> Seq {
        let first = arguments.first();
        let key = match function {
            Item::Function(function) => {
                return match function.as_ref() {
                    Function::Inline(lambda, captured) => self.apply_inline(lambda, captured, arguments),
                    Function::Named(name) => self.call(name, &arguments, &NOWHERE, env),
                };
            }
            Item::Map(_) => first.and_then(|key| self.atoms(key).into_iter().next()),
            Item::Array(_) => first.and_then(|at| at.items().first().cloned()),
            _ => return self.fail(|| "called something that is no function".to_string()),
        };
        let found = key.and_then(|key| self.member(function, &key));
        found.cloned().unwrap_or(Seq::Empty)
    }

    fn apply_inline(&self, lambda: &Lambda, captured: &Env, arguments: Vec<Seq>) -> Seq {
        let (wanted, given) = (lambda.parameters.len(), arguments.len());
        if wanted != given {
            return self.fail(|| format!("a function of {wanted} parameters got {given} arguments"));
        }
        let mut inner: Env = captured.clone();
        let values = arguments.into_iter().map(Bound::Now);
        inner.extend(lambda.parameters.iter().copied().zip(values));
        self.eval(&lambda.body, &NOWHERE, &mut inner)
    }

    pub fn each_value(&self, arguments: &[Expr], focus: &Focus, env: &mut Env) -> Vec<Seq> {
        arguments
            .iter()
            .map(|argument| self.eval(argument, focus, env))
            .collect()
    }

    /// Calls the function that an expression gives.
    pub fn call_dynamic(&self, base: &Expr, arguments: &[Expr], focus: &Focus, env: &mut Env) -> Seq {
        let function = self.eval(base, focus, env);
        let values = self.each_value(arguments, focus, env);
        match function.items() {
            [only] => self.apply(only, values, env),
            _ => self.fail(|| "called a sequence that is not one function".to_string()),
        }
    }

    pub fn variable(&self, env: &mut Env, name: u32) -> Option<Seq> {
        let later = match &env.iter().rev().find(|(known, _)| *known == name)?.1 {
            Bound::Now(value) => return Some(value.clone()),
            Bound::Later(later) => later.clone(),
        };
        if let Some(value) = later.done.get() {
            return Some(value.clone());
        }
        // The value sees the bindings that were in scope at its declaration: those are still the first ones.
        let newer = env.split_off(later.depth.min(env.len()));
        let focus = Focus {
            item: later.item.as_ref(),
            position: later.position,
            size: later.size,
        };
        let value = self.eval(&later.value, &focus, env);
        env.extend(newer);
        let _ = later.done.set(value.clone());
        Some(value)
    }

    /// The value of `body` with a variable set.
    pub fn eval_with(&self, body: &Expr, (name, value): (u32, Bound), focus: &Focus, env: &mut Env) -> Seq {
        env.push((name, value));
        let result = self.eval(body, focus, env);
        env.pop();
        result
    }
}

/// A value that is worked out on its first use, seeing the variables that are set now.
pub fn later(value: Arc<Expr>, focus: &Focus, env: &Env) -> Bound {
    Bound::Later(Arc::new(Later {
        value,
        item: focus.item.cloned(),
        position: focus.position,
        size: focus.size,
        depth: env.len(),
        done: OnceLock::new(),
    }))
}
