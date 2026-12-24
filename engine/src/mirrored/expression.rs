use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Node(String, Vec<Expr>),
    Name(String),
    Literal(String),
    Unknown,
}

impl Expr {
    pub fn operations(&self) -> usize {
        match self {
            Expr::Node(_, parts) => 1 + parts.iter().map(Expr::operations).sum::<usize>(),
            _ => 0,
        }
    }

    pub fn has_operator(&self) -> bool {
        match self {
            Expr::Node(kind, parts) => {
                !(kind.starts_with("call ") || kind.starts_with("new "))
                    || parts.iter().any(Expr::has_operator)
            }
            _ => false,
        }
    }

    pub fn has_call(&self) -> bool {
        match self {
            Expr::Node(kind, parts) => {
                kind.starts_with("call ") || parts.iter().any(Expr::has_call)
            }
            _ => false,
        }
    }

    pub fn size(&self) -> usize {
        match self {
            Expr::Node(_, parts) => 1 + parts.iter().map(Expr::size).sum::<usize>(),
            _ => 1,
        }
    }

    pub fn substituted(&self, names: &HashMap<String, Expr>) -> Expr {
        match self {
            Expr::Name(name) => names.get(name).cloned().unwrap_or_else(|| self.clone()),
            Expr::Node(kind, parts) => Expr::Node(
                kind.clone(),
                parts.iter().map(|part| part.substituted(names)).collect(),
            ),
            _ => self.clone(),
        }
    }

    pub fn same(&self, other: &Expr) -> bool {
        match (self, other) {
            (Expr::Node(kind, parts), Expr::Node(other_kind, others)) => {
                kind == other_kind
                    && parts.len() == others.len()
                    && parts
                        .iter()
                        .zip(others)
                        .all(|(left, right)| left.same(right))
            }
            (Expr::Name(left), Expr::Name(right)) => left == right,
            (Expr::Literal(left), Expr::Literal(right)) => left == right,
            _ => false,
        }
    }
}
