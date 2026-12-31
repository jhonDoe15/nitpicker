//! A condition read as `&&`, `||` and `!` over leaves.
use crate::typescript::rules::logic_terms::{Term, key, logical, not};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    And,
    Or,
}

impl Op {
    pub fn dual(self) -> Op {
        match self {
            Op::And => Op::Or,
            Op::Or => Op::And,
        }
    }

    pub fn operator(self) -> &'static str {
        match self {
            Op::And => "&&",
            Op::Or => "||",
        }
    }
}

/// A leaf keeps who it is through every rewrite: `id` is its place among the leaves of the first skeleton.
#[derive(Debug)]
pub struct Leaf {
    pub id: usize,
    pub term: Term,
    pub text: String,
}

#[derive(Clone, Debug)]
pub enum Skeleton {
    Leaf(Rc<Leaf>),
    Not(Box<Skeleton>),
    Chain(Op, Vec<Skeleton>),
}

impl Skeleton {
    pub fn kids(&self) -> &[Skeleton] {
        match self {
            Skeleton::Leaf(_) => &[],
            Skeleton::Not(kid) => std::slice::from_ref(kid.as_ref()),
            Skeleton::Chain(_, kids) => kids,
        }
    }
}

/// `chain`: operands of the same operator are flattened in, and a single operand stands alone.
pub fn chain(op: Op, kids: Vec<Skeleton>) -> Skeleton {
    let mut parts = Vec::new();
    for kid in kids {
        match kid {
            Skeleton::Chain(inner, inner_kids) if inner == op => parts.extend(inner_kids),
            other => parts.push(other),
        }
    }
    if parts.len() == 1 {
        return parts.pop().expect("one operand");
    }
    Skeleton::Chain(op, parts)
}

fn connective(term: &Term) -> Option<Option<Op>> {
    if term.is_not() {
        return Some(None);
    }
    if term.is_logical("&&") {
        return Some(Some(Op::And));
    }
    term.is_logical("||").then_some(Some(Op::Or))
}

/// What the skeleton of a term reads the texts of its leaves from: the node each part of the term came from.
pub struct Source<'s, From> {
    pub child: &'s dyn Fn(&From, usize) -> From,
    pub text: &'s dyn Fn(&Term, &From) -> String,
}

fn build<From>(term: &Term, from: &From, source: &Source<From>, next: &mut usize) -> Skeleton {
    let Some(op) = connective(term) else {
        let leaf = Leaf {
            id: *next,
            term: term.clone(),
            text: (source.text)(term, from),
        };
        *next += 1;
        return Skeleton::Leaf(Rc::new(leaf));
    };
    let kids: Vec<Skeleton> = term
        .children
        .iter()
        .enumerate()
        .map(|(at, child)| build(child, &(source.child)(from, at), source, next))
        .collect();
    match op {
        None => Skeleton::Not(Box::new(kids.into_iter().next().expect("operand of a negation"))),
        Some(op) => chain(op, kids),
    }
}

pub fn skeleton_from<From>(root: &Term, from: &From, source: &Source<From>) -> Skeleton {
    build(root, from, source, &mut 0)
}

/// The skeleton of a term whose parts say themselves where they came from.
pub fn skeleton_of(root: &Term, text: &dyn Fn(&Term) -> String) -> Skeleton {
    let source = Source {
        child: &|(), _| (),
        text: &|term, ()| text(term),
    };
    skeleton_from(root, &(), &source)
}

pub fn leaves_of(root: &Skeleton) -> Vec<Rc<Leaf>> {
    let mut found = Vec::new();
    collect_leaves(root, &mut found);
    found
}

fn collect_leaves(node: &Skeleton, found: &mut Vec<Rc<Leaf>>) {
    match node {
        Skeleton::Leaf(leaf) => found.push(Rc::clone(leaf)),
        other => other.kids().iter().for_each(|kid| collect_leaves(kid, found)),
    }
}

pub fn term_of(root: &Skeleton) -> Term {
    match root {
        Skeleton::Leaf(leaf) => leaf.term.clone(),
        Skeleton::Not(kid) => not(term_of(kid)),
        Skeleton::Chain(op, kids) => {
            let mut terms = kids.iter().map(term_of);
            let first = terms.next().expect("operands of a chain");
            terms.fold(first, |left, right| logical(Some(op.operator()), vec![left, right]))
        }
    }
}

pub fn skeleton_key(root: &Skeleton) -> String {
    key(&term_of(root))
}
