//! `one-row.mts`: the filter of a query compares every column of one unique key of its table with a value, and each
//! joined table gives one row for it.
use super::keys::{Fact, Kind, Tables, UniqueKey, comparison_facts, condition_facts, id_key, unique_keys};
use super::{first_argument, named, tables};
use crate::typescript::rules::queries::chains::{QueryChain, Step};
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::view::Node;
use std::path::Path;

const ALTERNATIVE_STEPS: [&str; 3] = ["union", "intersect", "except"];

/// The queried table, or a joined one with the step that joins it.
struct Source<'v, 's> {
    label: Option<String>,
    node: Option<Node<'s>>,
    join: Option<&'v Step<'s>>,
}

/// `isCertainText`: whether every value the fact leaves is one that the condition allows.
fn is_certain_text(condition: &Fact, fact: &Fact) -> bool {
    match (condition.kind == Kind::NoneOf, fact.kind == Kind::NoneOf) {
        (true, true) => condition.texts.iter().all(|text| fact.texts.contains(text)),
        (true, false) => !fact.texts.iter().any(|text| condition.texts.contains(text)),
        (false, true) => false,
        (false, false) => fact.texts.iter().all(|text| condition.texts.contains(text)),
    }
}

/// `isCertain`: whether a fact of the filter makes the condition of a partial index true.
fn is_certain(condition: &Fact, fact: &Fact) -> bool {
    if fact.column != condition.column {
        return false;
    }
    if condition.kind == Kind::Null || fact.kind == Kind::Null {
        return condition.kind == fact.kind;
    }
    condition.kind == Kind::Set || (!condition.texts.is_empty() && !fact.texts.is_empty() && is_certain_text(condition, fact))
}

fn is_fixed(facts: &[Fact], key: &UniqueKey) -> bool {
    key.columns.iter().all(|column| facts.iter().any(|fact| fact.kind == Kind::Value && fact.column == *column))
        && key.only.iter().all(|condition| facts.iter().any(|fact| is_certain(condition, fact)))
}

fn where_facts<'s>(tables: &Tables<'_, '_, 's>, step: &Step<'s>) -> Vec<Fact> {
    let arguments = step.call.nodes("arguments");
    if let [column, value] = arguments.as_slice()
        && tables.column_of(Some(*column)).is_some()
    {
        return tables.value_fact(Some(*column), Some(*value)).into_iter().collect();
    }
    match comparison_facts(tables, &arguments) {
        Some(compared) => vec![compared],
        None => condition_facts(tables, arguments.first().copied()).facts,
    }
}

/// `columnFacts`: a column of the joined table named by itself, as in `join('b', 'b.id', 'a.b_id')`.
fn column_fact(tables: &Tables, condition: Node) -> Option<Fact> {
    tables.column_of(Some(condition))?.owner?;
    Some(Fact { column: tables.own_column(Some(condition))?, kind: Kind::Value, texts: Vec::new() })
}

fn is_filter(step: &Step) -> bool {
    named(step, &["where", "andWhere"])
}

/// `OUTER_JOIN`: a join that brings back rows which the conditions of the joins before it left out.
fn is_outer_join(step: &Step) -> bool {
    let name = step.name.as_deref().unwrap_or_default().to_ascii_lowercase();
    name.starts_with("right") || name.starts_with("full")
}

fn step_facts<'s>(tables: &Tables<'_, '_, 's>, step: &Step<'s>, source: &Source<'_, 's>) -> Vec<Fact> {
    if is_filter(step) {
        return where_facts(tables, step);
    }
    let own = source.join.is_some_and(|join| std::ptr::eq(join, step));
    if !own && !named(step, &["join", "innerJoin"]) {
        return Vec::new();
    }
    let conditions = step.call.nodes("arguments").into_iter().skip(1);
    let facts = conditions.flat_map(|condition| match tables.column_of(Some(condition)).filter(|_| own) {
        Some(_) => column_fact(tables, condition).into_iter().collect(),
        None => condition_facts(tables, Some(condition)).facts,
    });
    facts.collect()
}

/// `isOneRow`: takes away each table that has one row for the values and for the rows of the tables taken before it.
fn is_one_row<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, steps: &[Step<'s>], mut open: Vec<Source<'_, 's>>) -> bool {
    let module = Module { scopes: scope.module.scopes, path, imported: false };
    let outer = steps.iter().any(is_outer_join);
    while !open.is_empty() {
        let known: Vec<Option<String>> = open.iter().map(|source| source.label.clone()).collect();
        let fixed = open.iter().position(|source| {
            let tables = Tables { module: Some(module), passed: Vec::new(), depth: 0, wanted: source.label.clone(), known: known.clone() };
            let facts: Vec<Fact> = steps.iter().filter(|step| !outer || is_filter(step)).flat_map(|step| step_facts(&tables, step, source)).collect();
            !facts.is_empty() && unique_keys(module, source.node).iter().any(|key| is_fixed(&facts, key))
        });
        let Some(fixed) = fixed else { return false };
        open.remove(fixed);
    }
    true
}

fn is_join(step: &Step) -> bool {
    step.name.as_deref().is_some_and(|name| name.to_ascii_lowercase().contains("join"))
}

fn is_alternative(step: &Step) -> bool {
    step.name.as_deref().is_some_and(|name| (name.starts_with("or") && !name.starts_with("order")) || ALTERNATIVE_STEPS.iter().any(|start| name.starts_with(start)))
}

/// `chainFixesRow`.
pub fn chain_fixes_row<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, chain: &QueryChain<'s>) -> bool {
    let steps = &chain.steps;
    let takes_entities = steps.iter().any(|step| named(step, &["take"]));
    let module = Module { scopes: scope.module.scopes, path, imported: false };
    let source = |node: Option<Node<'s>>, join| Source { label: tables::table_label(module, node), node, join };
    let joins = steps.iter().filter(|step| !takes_entities && is_join(step)).map(|join| source(first_argument(join.call), Some(join)));
    let sources: Vec<Source> = std::iter::once(source(tables::queried_node(steps, chain.root), None)).chain(joins).collect();
    !steps.iter().any(is_alternative) && sources.iter().skip(1).all(|joined| joined.label.is_some()) && is_one_row(scope, path, steps, sources)
}

/// `optionsFixId`.
pub fn options_fix_id<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, filter: Option<Node<'s>>) -> bool {
    let module = Module { scopes: scope.module.scopes, path, imported: false };
    let tables = Tables { module: Some(module), passed: Vec::new(), depth: 0, wanted: None, known: Vec::new() };
    is_fixed(&condition_facts(&tables, filter).facts, &id_key())
}
