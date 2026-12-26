use crate::stated::blocks::parts::{At, FUNCTIONS, Kind, Tree};
use crate::stated::blocks::source::{Block, Source};
use std::collections::BTreeSet;
use std::ops::Range;

const CHANGES: &[&str] = &[
    "set", "add", "put", "push", "append", "delete", "remove", "sort", "splice", "clear", "write", "with",
];

type Names<'t> = BTreeSet<&'t str>;

fn named<'t>(source: &Source<'t>, within: impl Iterator<Item = At>, kinds: &'static [Kind]) -> Names<'t> {
    within
        .filter(|at| source.tree.is(*at, kinds))
        .map(|at| source.written(at))
        .collect()
}

fn declared<'t>(source: &Source<'t>, statement: At) -> Names<'t> {
    let tree = &source.tree;
    let holders: Vec<At> = match tree.kind(statement) {
        Kind::Declaration => {
            let declarators = tree
                .children(statement)
                .filter(|child| tree.kind(*child) == Kind::Declarator);
            declarators.filter_map(|declarator| tree.child(declarator, 0)).collect()
        }
        Kind::DeclaredFunction | Kind::Class | Kind::If => tree.child(statement, 0).into_iter().collect(),
        _ => Vec::new(),
    };
    named(
        source,
        holders.into_iter().flat_map(|holder| tree.own(holder, FUNCTIONS)),
        &[Kind::Binding],
    )
}

fn assigned<'t>(source: &Source<'t>, statement: At) -> Names<'t> {
    let tree = &source.tree;
    let changes = tree
        .within(statement)
        .filter(|at| tree.is(*at, &[Kind::Set, Kind::Change, Kind::Update]));
    let targets = changes
        .filter_map(|change| tree.child(change, 0))
        .map(|target| tree.bare(target));
    let names = targets.flat_map(|target| match tree.kind(target) {
        Kind::List => tree.within(target),
        _ => target..target + 1,
    });
    named(source, names, &[Kind::Name])
}

fn receiver(source: &Source, at: At) -> Option<At> {
    let tree = &source.tree;
    match tree.kind(at) {
        Kind::Set | Kind::Change | Kind::Update | Kind::Delete => tree.child(at, 0),
        Kind::Call => {
            let called = tree.child(at, 0).map(|called| tree.bare(called))?;
            let method = tree.last_child(called).filter(|_| tree.kind(called) == Kind::Member)?;
            let changes = CHANGES.iter().any(|start| source.written(method).starts_with(start));
            tree.child(called, 0).filter(|_| changes)
        }
        _ => None,
    }
}

fn written<'t>(source: &Source<'t>, statement: At) -> Names<'t> {
    let tree = &source.tree;
    let mut names = declared(source, statement);
    names.extend(assigned(source, statement));
    for mut at in tree.within(statement).filter_map(|at| receiver(source, at)) {
        while let (Kind::Member | Kind::Index | Kind::Wrapped, Some(inner)) = (tree.kind(at), tree.child(at, 0)) {
            at = inner;
        }
        if tree.kind(at) == Kind::Name {
            names.insert(source.written(at));
        }
    }
    names
}

fn used<'t>(source: &Source<'t>, statement: At) -> Names<'t> {
    named(source, source.tree.within(statement), &[Kind::Name, Kind::Binding])
}

fn jumps(tree: &Tree, statement: At) -> bool {
    tree.own(statement, FUNCTIONS).any(|at| {
        let held = |kinds: &[Kind]| {
            tree.above(at)
                .take_while(|up| *up >= statement)
                .any(|up| tree.is(up, kinds))
        };
        match tree.kind(at) {
            Kind::Jump => true,
            Kind::Continue => !held(&[Kind::Loop]),
            Kind::Break => !held(&[Kind::Loop, Kind::Switch]),
            _ => false,
        }
    })
}

fn breaks(tree: &Tree, switch: At) -> bool {
    let inside = |at: At| tree.above(at).find(|up| tree.is(*up, &[Kind::Loop, Kind::Switch]));
    tree.own(switch, FUNCTIONS)
        .any(|at| tree.kind(at) == Kind::Break && inside(at) == Some(switch))
}

fn never_ends(tree: &Tree, at: At) -> bool {
    let last = |at: At| tree.last_child(at).is_some_and(|last| never_ends(tree, last));
    match tree.kind(at) {
        Kind::Return | Kind::Throw => true,
        Kind::Block | Kind::Held | Kind::Catch | Kind::Finally | Kind::Case | Kind::Default | Kind::Rule => last(at),
        Kind::If => tree.child(at, 2).is_some() && tree.children(at).skip(1).all(|way| never_ends(tree, way)),
        Kind::Try => {
            let ways = |finally: bool| {
                let ways = tree
                    .children(at)
                    .filter(|way| tree.is(*way, &[Kind::Block, Kind::Catch, Kind::Finally]));
                ways.filter(move |way| (tree.kind(*way) == Kind::Finally) == finally)
            };
            ways(true).any(|way| never_ends(tree, way)) || ways(false).all(|way| never_ends(tree, way))
        }
        Kind::Switch => tree.children(at).any(|case| tree.kind(case) == Kind::Default) && last(at) && !breaks(tree, at),
        _ => false,
    }
}

fn leaves(tree: &Tree, statement: At) -> bool {
    tree.own(statement, FUNCTIONS)
        .any(|at| tree.is(at, &[Kind::Return, Kind::Throw]))
}

fn returns(tree: &Tree, statement: At) -> bool {
    tree.own(statement, FUNCTIONS).any(|at| tree.kind(at) == Kind::Return)
}

fn after(source: &Source, block: &Block) -> Range<At> {
    let tree = &source.tree;
    let case = tree.is(block.list, &[Kind::Case, Kind::Default]);
    let scope = tree.parent(block.list).filter(|_| case).unwrap_or(block.list);
    tree.within(block.last()).end..tree.within(scope).end
}

fn belong_together(source: &Source, block: &Block) -> bool {
    let writes: Vec<Names> = block
        .statements
        .iter()
        .map(|statement| written(source, *statement))
        .collect();
    let names: Vec<Names> = block
        .statements
        .iter()
        .map(|statement| used(source, *statement))
        .collect();
    let tied = |one: usize, other: usize| {
        let early = one.min(other);
        !writes[one].is_disjoint(&names[other])
            || !writes[other].is_disjoint(&names[one])
            || one.abs_diff(other) == 1 && leaves(&source.tree, block.statements[early])
    };
    let mut reached = vec![0];
    let mut next = 0;
    while let Some(one) = reached.get(next).copied() {
        let found: Vec<usize> = (0..names.len())
            .filter(|other| !reached.contains(other) && tied(one, *other))
            .collect();
        reached.extend(found);
        next += 1;
    }
    reached.len() == block.statements.len()
}

pub fn one_function(source: &Source, block: &Block) -> bool {
    let tree = &source.tree;
    let statements = &block.statements;
    if statements.iter().any(|statement| jumps(tree, *statement)) {
        return false;
    }
    if statements.iter().any(|statement| returns(tree, *statement)) && !never_ends(tree, block.last()) {
        return false;
    }
    let rest = after(source, block);
    let read = |name: &&str| source.named_within(name, rest.clone());
    let made: Vec<Names> = statements
        .iter()
        .map(|statement| declared(source, *statement).into_iter().filter(read).collect())
        .collect();
    let inner = named(
        source,
        statements.iter().flat_map(|statement| tree.within(*statement)),
        &[Kind::Binding],
    );
    let changed: Names = statements
        .iter()
        .flat_map(|statement| assigned(source, *statement))
        .collect();
    let results = made.iter().map(BTreeSet::len).sum::<usize>() + changed.difference(&inner).count();
    let linked = (0..statements.len() - 1).all(|at| {
        let later = || {
            statements[at + 1..]
                .iter()
                .any(|later| !used(source, *later).is_disjoint(&made[at]))
        };
        made[at].is_empty() || later()
    });
    results <= 1 && linked && belong_together(source, block)
}
