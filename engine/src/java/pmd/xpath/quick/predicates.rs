use crate::java::pmd::xpath::eval::nodes_only;
use crate::java::pmd::xpath::parse::{Expr, Key, gives_a_flag};
use std::ops::Deref;

#[derive(Debug, Clone)]
pub struct Predicates {
    list: Vec<Expr>,
    pub one_by_one: bool,
}

impl From<Vec<Expr>> for Predicates {
    fn from(list: Vec<Expr>) -> Predicates {
        let one_by_one = list
            .iter()
            .all(|predicate| condition(predicate) && !asks_place(predicate));
        Predicates { list, one_by_one }
    }
}

impl Deref for Predicates {
    type Target = [Expr];
    fn deref(&self) -> &[Expr] {
        &self.list
    }
}

fn condition(predicate: &Expr) -> bool {
    match predicate {
        Expr::And(..)
        | Expr::Or(..)
        | Expr::General(..)
        | Expr::Single(..)
        | Expr::Nodes(..)
        | Expr::Quantified(..) => true,
        Expr::Call(name, _) => gives_a_flag(name.as_ref()),
        _ => nodes_only(predicate),
    }
}

fn key_asks(key: &Key) -> bool {
    matches!(key, Key::Computed(inner) if asks_place(inner))
}

fn asks_place(expr: &Expr) -> bool {
    match expr {
        Expr::Call(name, arguments) => matches!(name.as_ref(), "position" | "last") || arguments.iter().any(asks_place),
        Expr::Reference(name, _) => matches!(name.as_ref(), "position" | "last"),
        Expr::Whole(_) | Expr::Real(_) | Expr::Text(_) | Expr::Fixed(_) | Expr::Variable(_) => false,
        Expr::Context | Expr::Root | Expr::Step(..) | Expr::Inline(_) => false,
        Expr::Path(base, _) | Expr::Filter(base, _) | Expr::Each(base, _) => asks_place(base),
        Expr::Sequence(parts) | Expr::Array(parts) => parts.iter().any(asks_place),
        Expr::Dynamic(function, arguments) => asks_place(function) || arguments.iter().any(asks_place),
        Expr::Map(entries) => entries.iter().any(|(key, value)| asks_place(key) || asks_place(value)),
        Expr::Lookup(base, key) => asks_place(base) || key_asks(key),
        Expr::OwnLookup(key) => key_asks(key),
        Expr::Let(_, value, body, _) => asks_place(value) || asks_place(body),
        Expr::If(condition, then, otherwise) => [condition, then, otherwise].into_iter().any(|part| asks_place(part)),
        Expr::For(_, left, right)
        | Expr::Quantified(_, _, left, right)
        | Expr::Or(left, right)
        | Expr::And(left, right)
        | Expr::General(_, left, right)
        | Expr::Single(_, left, right)
        | Expr::Nodes(_, left, right)
        | Expr::Concat(left, right)
        | Expr::Range(left, right)
        | Expr::Math(_, left, right)
        | Expr::Sets(_, left, right) => asks_place(left) || asks_place(right),
        Expr::Negate(inner) => asks_place(inner),
    }
}
