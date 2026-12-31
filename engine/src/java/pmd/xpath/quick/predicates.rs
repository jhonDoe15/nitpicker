use crate::java::pmd::xpath::eval::by_attribute::narrows;
use crate::java::pmd::xpath::eval::nodes_only;
use crate::java::pmd::xpath::parse::{Expr, gives_a_flag};
use std::ops::Deref;

#[derive(Debug, Clone)]
pub struct Predicates {
    list: Vec<Expr>,
    pub one_by_one: bool,
    /// Whether the first one can be answered from `eval::by_attribute`.
    pub narrows: bool,
}

impl From<Vec<Expr>> for Predicates {
    fn from(list: Vec<Expr>) -> Predicates {
        let one_by_one = list
            .iter()
            .all(|predicate| condition(predicate) && !asks_place(predicate));
        let narrows = one_by_one && narrows(&list);
        Predicates {
            list,
            one_by_one,
            narrows,
        }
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

fn asks_place(expr: &Expr) -> bool {
    match expr {
        Expr::Call(name, _) | Expr::Reference(name, _) if matches!(name.as_ref(), "position" | "last") => true,
        Expr::Step(..) | Expr::Inline(_) => false,
        Expr::Path(base, _) | Expr::Filter(base, _) | Expr::Each(base, _) => asks_place(base),
        _ => expr.parts().into_iter().any(asks_place),
    }
}
