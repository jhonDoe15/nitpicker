//! Works out the value of an expression.
use super::super::parse::Expr;
use super::super::value::{Bound, Env, Function, Item, Seq};
use super::calls::later;
use super::conditions::is_condition;
use super::operators::{nodes, sets};
use super::{Focus, Machine, in_order};
use std::sync::Arc;

fn add(all: &mut Vec<Item>, found: Seq) {
    match found {
        Seq::Empty => {}
        Seq::One(item) => all.push(item),
        Seq::Many(items) => all.extend_from_slice(&items),
    }
}

impl Machine<'_, '_> {
    pub fn eval(&self, expr: &Expr, focus: &Focus, env: &mut Env) -> Seq {
        match expr {
            Expr::Whole(whole) => Seq::whole(*whole),
            Expr::Real(real) => Seq::One(Item::Real(*real)),
            Expr::Text(text) => Seq::One(Item::Text(text.0.clone())),
            Expr::Variable(name) => self
                .variable(env, *name)
                .unwrap_or_else(|| self.fail(|| format!("variable {name} is not set"))),
            Expr::Context => self
                .focused(focus, "no context item")
                .map_or(Seq::Empty, |item| Seq::One(item.clone())),
            Expr::Root => Seq::One(Item::Doc),
            Expr::Fixed(known) => known.0.clone(),
            Expr::Sequence(parts) => {
                let mut all = Vec::new();
                for part in parts {
                    add(&mut all, self.eval(part, focus, env));
                }
                Seq::from(all)
            }
            Expr::Step(axis, test, predicates) => match self.focused(focus, "a path step without a context item") {
                Some(item) => self.step(std::slice::from_ref(item), *axis, test, predicates, env),
                None => Seq::Empty,
            },
            Expr::Path(left, right) => self.path(left, right, focus, env),
            Expr::Each(left, right) => {
                let from = self.eval(left, focus, env);
                Seq::from(self.from_each(&from, right, env))
            }
            Expr::Filter(base, predicate) => {
                let from = self.eval(base, focus, env);
                if from.is_empty() {
                    return Seq::Empty;
                }
                Seq::from(self.filter(from.into_vec(), predicate, env))
            }
            Expr::Call(name, arguments) => {
                if is_condition(name.as_ref(), arguments) {
                    return Seq::flag(self.test(expr, focus, env));
                }
                let values = self.each_value(arguments, focus, env);
                self.call(name, &values, focus, env)
            }
            Expr::Dynamic(base, arguments) => self.call_dynamic(base, arguments, focus, env),
            Expr::Inline(lambda) => function(Function::Inline(lambda.0.clone(), env.clone())),
            Expr::Reference(name, _) => function(Function::Named(name.0.clone())),
            Expr::Map(entries) => {
                let mut built = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    let key = self.atoms(&self.eval(key, focus, env)).into_iter().next();
                    built.push((key.unwrap_or(Item::text("")), self.eval(value, focus, env)));
                }
                Seq::One(Item::Map(Arc::new(built)))
            }
            Expr::Array(members) => Seq::One(Item::Array(Arc::new(self.each_value(members, focus, env)))),
            Expr::Lookup(base, key) => {
                let from = self.eval(base, focus, env);
                self.lookup(&from, key, focus, env)
            }
            Expr::OwnLookup(key) => match self.focused(focus, "a lookup without a context item") {
                Some(item) => self.lookup(&Seq::One(item.clone()), key, focus, env),
                None => Seq::Empty,
            },
            Expr::Let(name, value, body, is_late) => {
                let value = if *is_late {
                    later(value.0.clone(), focus, env)
                } else {
                    Bound::Now(self.eval(value, focus, env))
                };
                self.eval_with(body, (*name, value), focus, env)
            }
            Expr::For(name, range, body) => {
                let mut all = Vec::new();
                for item in self.eval(range, focus, env).items() {
                    let value = Bound::Now(Seq::One(item.clone()));
                    add(&mut all, self.eval_with(body, (*name, value), focus, env));
                }
                Seq::from(all)
            }
            Expr::Quantified(every, name, range, body) => {
                let range = self.eval(range, focus, env);
                let ends = range.items().iter().any(|item| {
                    env.push((*name, Bound::Now(Seq::One(item.clone()))));
                    let holds = self.test(body, focus, env);
                    env.pop();
                    holds != *every
                });
                Seq::flag(ends != *every)
            }
            Expr::If(condition, then, otherwise) => {
                let is_met = self.test(condition, focus, env);
                self.eval(if is_met { then } else { otherwise }, focus, env)
            }
            Expr::Or(..) | Expr::And(..) => Seq::flag(self.test(expr, focus, env)),
            Expr::General(cmp, left, right) => Seq::flag(self.general(*cmp, left, right, focus, env)),
            Expr::Single(cmp, left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                self.single(*cmp, &left, &right)
            }
            Expr::Nodes(order, left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                nodes(*order, &left, &right)
            }
            Expr::Concat(left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                Seq::owned(self.string(&left) + &self.string(&right))
            }
            Expr::Range(left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                self.range(&left, &right)
            }
            Expr::Math(op, left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                self.math(*op, &left, &right)
            }
            Expr::Negate(inner) => self.negate(&self.eval(inner, focus, env)),
            Expr::Sets(op, left, right) => {
                let (left, right) = (self.eval(left, focus, env), self.eval(right, focus, env));
                sets(*op, left, right)
            }
        }
    }

    /// The item in focus; fails with `problem` when there is none.
    fn focused<'f>(&self, focus: &Focus<'f>, problem: &str) -> Option<&'f Item> {
        if focus.item.is_none() {
            self.fail(|| problem.to_string());
        }
        focus.item
    }

    fn path(&self, left: &Expr, right: &Expr, focus: &Focus, env: &mut Env) -> Seq {
        let from = self.eval(left, focus, env);
        if from.is_empty() {
            return Seq::Empty;
        }
        if let Expr::Step(axis, test, predicates) = right {
            return self.step(from.items(), *axis, test, predicates, env);
        }
        let all = self.from_each(&from, right, env);
        Seq::from(if all.iter().all(Item::is_node) {
            in_order(all)
        } else {
            all
        })
    }

    /// What an expression gives for each item in turn.
    fn from_each(&self, from: &Seq, expr: &Expr, env: &mut Env) -> Vec<Item> {
        let mut all = Vec::new();
        for focus in Focus::each(from.items()) {
            add(&mut all, self.eval(expr, &focus, env));
        }
        all
    }
}

fn function(function: Function) -> Seq {
    Seq::One(Item::Function(Arc::new(function)))
}
