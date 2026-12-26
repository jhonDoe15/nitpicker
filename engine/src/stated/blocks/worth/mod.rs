mod flow;
mod passes;
mod setup;

use super::parts::{At, FUNCTIONS, Kind};
use super::source::{Block, Source};

const ENOUGH_CALLS: usize = 3;
const LONGEST_LINE: usize = 400;
const OWN_NAMES: &[&str] = &["arguments", "__dirname", "__filename"];
const OBJECT_METHODS: &[&str] = &["equals", "hashCode", "toString", "compareTo"];

const LOGIC: &[Kind] = &[
    Kind::Compute,
    Kind::Logic,
    Kind::Minus,
    Kind::Delete,
    Kind::Unary,
    Kind::Update,
    Kind::Change,
    Kind::Index,
    Kind::Template,
    Kind::If,
    Kind::Loop,
    Kind::Switch,
    Kind::Try,
];

fn logic(source: &Source, block: &Block) -> bool {
    let tree = &source.tree;
    let mut calls = 0;
    for at in block.statements.iter().flat_map(|statement| tree.within(*statement)) {
        let kind = tree.kind(at);
        let filled = kind != Kind::Template || tree.child(at, 0).is_some();
        let computed = kind != Kind::Minus || tree.child(at, 0).is_some_and(|inner| tree.kind(inner) != Kind::Fixed);
        if LOGIC.contains(&kind) && filled && computed || source.java && kind == Kind::Function {
            return true;
        }
        calls += usize::from(matches!(kind, Kind::Call | Kind::New | Kind::Function));
    }
    !source.java && calls >= ENOUGH_CALLS
}

fn element(source: &Source, block: &Block) -> bool {
    let tree = &source.tree;
    let shown = |at: At| tree.kind(tree.bare(at)) == Kind::Markup;
    let picked = |value: At| {
        let mut ways = tree.children(value).skip(1);
        tree.kind(value) == Kind::Logic
            && tree.children(value).any(shown)
            && ways.all(|way| shown(way) || tree.kind(tree.bare(way)) == Kind::Fixed)
    };
    let value = passes::value(source, block.first()).filter(|_| block.statements.len() == 1);
    value.is_some_and(|value| shown(value) || picked(value))
}

fn object_method(source: &Source, block: &Block) -> bool {
    let named = |function| {
        let name = source
            .tree
            .child(function, 0)
            .filter(|name| source.tree.kind(*name) == Kind::Property)?;
        Some(source.written(name))
    };
    let mut around = source
        .tree
        .above(block.list)
        .filter(|up| source.tree.is(*up, FUNCTIONS));
    source.java
        && around
            .find_map(named)
            .is_some_and(|name| OBJECT_METHODS.contains(&name))
}

fn minified(source: &Source, block: &Block) -> bool {
    let (from, to) = (source.tree.part(block.first()).from, source.tree.part(block.last()).to);
    let near = from.saturating_sub(LONGEST_LINE + 1)..source.text.len().min(to + LONGEST_LINE + 1);
    source.text.as_bytes()[near]
        .split(|byte| *byte == b'\n')
        .any(|line| line.len() > LONGEST_LINE)
}

fn loads_a_neighbour(source: &Source, at: At) -> bool {
    let written = source.written(at);
    let loads = match source.tree.kind(at) {
        Kind::Call => written.starts_with("require"),
        Kind::Other => written.starts_with("import"),
        _ => false,
    };
    let mut given = source
        .tree
        .children(at)
        .filter(|given| source.tree.is(*given, &[Kind::Fixed, Kind::Template]));
    loads
        && given.next().is_some_and(|given| {
            source
                .written(given)
                .trim_start_matches(['"', '\'', '`'])
                .starts_with('.')
        })
}

fn tied_to_its_place(source: &Source, block: &Block) -> bool {
    let tree = &source.tree;
    let own = |at: At| match tree.kind(at) {
        Kind::This | Kind::Super => true,
        Kind::Name => !source.java && OWN_NAMES.contains(&source.written(at)),
        _ => !source.java && loads_a_neighbour(source, at),
    };
    block
        .statements
        .iter()
        .flat_map(|statement| tree.within(*statement))
        .any(own)
}

pub fn sharing(source: &Source, block: &Block) -> bool {
    !setup::is(source, block.first())
        && !setup::is(source, block.last())
        && logic(source, block)
        && !block.statements.iter().all(|statement| passes::on(source, *statement))
        && !tied_to_its_place(source, block)
        && !object_method(source, block)
        && !element(source, block)
        && !setup::behind_a_log_check(source, block)
        && !minified(source, block)
        && flow::one_function(source, block)
}
