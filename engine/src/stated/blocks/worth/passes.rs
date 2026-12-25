use crate::stated::blocks::parts::{At, Kind};
use crate::stated::blocks::source::Source;

const HOLDS: &[Kind] = &[
    Kind::DeclaredFunction,
    Kind::Class,
    Kind::Set,
    Kind::Change,
    Kind::Update,
];

pub fn value(source: &Source, statement: At) -> Option<At> {
    let tree = &source.tree;
    match tree.kind(statement) {
        Kind::Expression | Kind::Return => tree.child(statement, 0).map(|written| tree.bare(written)),
        Kind::Declaration => {
            let mut declared = tree
                .children(statement)
                .filter(|child| tree.kind(*child) == Kind::Declarator);
            let only = declared.next().filter(|_| declared.next().is_none())?;
            tree.child(only, 1).map(|written| tree.bare(written))
        }
        _ => None,
    }
}

fn fixed(source: &Source, at: At) -> bool {
    let at = source.tree.bare(at);
    let number = |inner: Option<At>| inner.is_some_and(|inner| source.tree.kind(inner) == Kind::Fixed);
    match source.tree.kind(at) {
        Kind::Fixed => true,
        Kind::Minus => number(source.tree.child(at, 0)),
        Kind::Name => source.written(at) == "undefined",
        _ => false,
    }
}

pub fn plain(source: &Source, at: At) -> bool {
    let tree = &source.tree;
    let mut pending = vec![at];
    while let Some(at) = pending.pop() {
        let at = tree.bare(at);
        match tree.kind(at) {
            Kind::Name | Kind::Property | Kind::This | Kind::Super | Kind::Fixed | Kind::Type | Kind::Minus => {}
            Kind::Template | Kind::List | Kind::Call | Kind::New => pending.extend(tree.children(at)),
            Kind::Member => pending.extend(tree.child(at, 0)),
            Kind::Pair => pending.extend(tree.last_child(at)),
            Kind::Compute if tree.children(at).any(|side| fixed(source, side)) => pending.extend(tree.children(at)),
            _ => return false,
        }
    }
    true
}

fn unread_call(source: &Source, statement: At) -> bool {
    let tree = &source.tree;
    let written = value(source, statement).filter(|_| tree.kind(statement) == Kind::Expression);
    let void = |written: &At| tree.kind(*written) == Kind::Void;
    let called = written.map(|written| {
        if void(&written) {
            tree.child(written, 0)
        } else {
            Some(written)
        }
    });
    called.flatten().is_some_and(|call| {
        let call = tree.bare(call);
        let functions = || {
            tree.own(call, &[Kind::Function])
                .filter(|at| tree.kind(*at) == Kind::Function)
        };
        tree.kind(call) == Kind::Call
            && !tree.own(call, &[Kind::Function]).any(|at| tree.is(at, HOLDS))
            && functions().all(|function| only_passes(source, function))
    })
}

fn only_passes(source: &Source, function: At) -> bool {
    let tree = &source.tree;
    let Some(body) = tree.last_child(function) else {
        return false;
    };
    if tree.kind(body) == Kind::Block {
        return tree.child(body, 0).is_some() && tree.children(body).all(|inner| on(source, inner));
    }
    let body = tree.bare(body);
    matches!(tree.kind(body), Kind::Call | Kind::New) && plain(source, body)
}

pub fn on(source: &Source, statement: At) -> bool {
    let tree = &source.tree;
    if unread_call(source, statement) {
        return true;
    }
    let Some(value) = value(source, statement) else {
        return false;
    };
    match tree.kind(value) {
        Kind::Function if tree.kind(statement) != Kind::Return => only_passes(source, value),
        Kind::Set => tree.children(value).all(|side| plain(source, side)),
        _ => plain(source, value),
    }
}
