//! `one-row.mts`: the filter of a query compares every column of one unique key of its table with a value, and each
//! joined table gives one row for it.
use super::keys::{
    Branches, Column, Fact, Kind, Tables, UniqueKey, column_key, comparison_facts, condition_facts,
    holds_in_each_branch, id_key, unique_keys,
};
use super::{first_argument, named, tables};
use crate::typescript::rules::queries::chains::{QueryChain, Step};
use crate::typescript::rules::queries::libraries::QueryScope;
use crate::typescript::rules::queries::order::relations::RelationKeys;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::view::Node;
use std::path::Path;

const INNER_JOINS: [&str; 2] = ["join", "innerJoin"];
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
    condition.kind == Kind::Set
        || (!condition.texts.is_empty() && !fact.texts.is_empty() && is_certain_text(condition, fact))
}

fn is_fixed(facts: &[Fact], key: &UniqueKey) -> bool {
    let fixes = |fact: &Fact| fact.kind == Kind::Value || (key.one_null && fact.kind == Kind::Null);
    key.columns
        .iter()
        .all(|column| facts.iter().any(|fact| fact.column == *column && fixes(fact)))
        && key
            .only
            .iter()
            .all(|condition| facts.iter().any(|fact| is_certain(condition, fact)))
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
    Some(Fact {
        column: tables.own_column(Some(condition))?,
        kind: Kind::Value,
        texts: Vec::new(),
    })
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
    if !own && !named(step, &INNER_JOINS) {
        return Vec::new();
    }
    let conditions = step.call.nodes("arguments").into_iter().skip(1);
    let facts = conditions.flat_map(|condition| match tables.column_of(Some(condition)).filter(|_| own) {
        Some(_) => column_fact(tables, condition).into_iter().collect(),
        None => condition_facts(tables, Some(condition)).facts,
    });
    facts.collect()
}

/// One reading of a query, for one way that each condition in its filter can go.
struct Query<'q, 'c, 'a, 's> {
    module: Module<'c, 'a, 's>,
    steps: &'q [Step<'s>],
    outer: bool,
    branches: &'q Branches,
}

impl<'s> Query<'_, '_, '_, 's> {
    fn tables(&self, wanted: Option<String>, known: Vec<Option<String>>) -> Tables<'_, '_, 's> {
        Tables {
            module: Some(self.module),
            passed: Vec::new(),
            depth: 0,
            branches: Some(self.branches),
            within: String::new(),
            wanted,
            known,
        }
    }

    fn source_facts(&self, source: &Source<'_, 's>, open: &[&Source<'_, 's>]) -> Vec<Fact> {
        let tables = self.tables(
            source.label.clone(),
            open.iter().map(|source| source.label.clone()).collect(),
        );
        self.steps
            .iter()
            .filter(|step| !self.outer || is_filter(step))
            .flat_map(|step| step_facts(&tables, step, source))
            .collect()
    }

    /// `openSources`: takes away each table that has one row for the values and for the rows of the tables taken
    /// before it.
    fn open_sources<'o, 'v>(&self, sources: &'o [Source<'v, 's>]) -> Vec<&'o Source<'v, 's>> {
        let mut open: Vec<&Source> = sources.iter().collect();
        while let Some(fixed) = open.iter().position(|source| {
            let facts = self.source_facts(source, &open);
            !facts.is_empty()
                && unique_keys(self.module, source.node)
                    .iter()
                    .any(|key| is_fixed(&facts, key))
        }) {
            open.remove(fixed);
        }
        open
    }

    /// `isSettled`: a column that has one value in all rows.
    fn is_settled(&self, sources: &[Source<'_, 's>], open: &[&Source<'_, 's>], node: Node<'s>) -> bool {
        let Some(Column {
            owner: Some(owner),
            name: Some(name),
        }) = self.tables(None, Vec::new()).column_of(Some(node))
        else {
            return false;
        };
        let Some(source) = sources
            .iter()
            .find(|source| source.label.as_deref() == Some(owner.as_str()))
        else {
            return false;
        };
        let fixed = !open.iter().any(|other| std::ptr::eq(*other, source));
        fixed
            || self
                .source_facts(source, open)
                .iter()
                .any(|fact| fact.kind == Kind::Value && fact.column == column_key(&name))
    }

    /// `givesOneGroup`: an outer join adds rows without a match, so what it compares fixes no group.
    fn gives_one_group(&self, sources: &[Source<'_, 's>]) -> bool {
        let groups: Vec<Node> = self
            .steps
            .iter()
            .filter(|step| named(step, &["groupBy"]))
            .flat_map(|step| step.call.nodes("arguments"))
            .collect();
        let steps: Vec<Step> = self
            .steps
            .iter()
            .filter(|step| is_filter(step) || named(step, &INNER_JOINS))
            .cloned()
            .collect();
        let certain = Query {
            module: self.module,
            steps: &steps,
            outer: self.outer,
            branches: self.branches,
        };
        let open = certain.open_sources(sources);
        !groups.is_empty() && groups.iter().all(|group| certain.is_settled(sources, &open, *group))
    }

    fn gives_one_row(&self, sources: &[Source<'_, 's>]) -> bool {
        self.open_sources(sources).is_empty() || self.gives_one_group(sources)
    }
}

fn is_join(step: &Step) -> bool {
    step.name
        .as_deref()
        .is_some_and(|name| name.to_ascii_lowercase().contains("join"))
}

fn is_alternative(step: &Step) -> bool {
    step.name.as_deref().is_some_and(|name| {
        (name.starts_with("or") && !name.starts_with("order"))
            || ALTERNATIVE_STEPS.iter().any(|start| name.starts_with(start))
    })
}

/// `chainFixesRow`.
pub fn chain_fixes_row<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, chain: &QueryChain<'s>) -> bool {
    let steps = &chain.steps;
    let outer = steps.iter().any(is_outer_join);
    let takes_entities = steps.iter().any(|step| named(step, &["take"]));
    let module = Module {
        scopes: scope.module.scopes,
        path,
        imported: false,
    };
    let source = |node: Option<Node<'s>>, join| Source {
        label: tables::table_label(module, node),
        node,
        join,
    };
    let joins = steps
        .iter()
        .filter(|step| !takes_entities && is_join(step))
        .map(|join| source(first_argument(join.call), Some(join)));
    let sources: Vec<Source> = std::iter::once(source(tables::queried_node(steps, chain.root), None))
        .chain(joins)
        .collect();
    !steps.iter().any(is_alternative)
        && sources.iter().skip(1).all(|joined| joined.label.is_some())
        && holds_in_each_branch(|branches| {
            Query {
                module,
                steps,
                outer,
                branches,
            }
            .gives_one_row(&sources)
        })
}

/// `optionsFixRow`: the `where` option fixes the `id`, or a unique key together with the parent of the list.
pub fn options_fix_row<'s>(
    scope: &QueryScope<'_, '_, 's>,
    path: &Path,
    filter: Option<Node<'s>>,
    relation: Option<&RelationKeys>,
) -> bool {
    let module = Module {
        scopes: scope.module.scopes,
        path,
        imported: false,
    };
    let given = relation
        .into_iter()
        .flat_map(|relation| &relation.fixed)
        .map(|name| Fact {
            column: column_key(name),
            kind: Kind::Value,
            texts: Vec::new(),
        });
    let given: Vec<Fact> = given.collect();
    let key_of = |key: &Vec<String>| UniqueKey {
        columns: key.iter().map(|name| column_key(name)).collect(),
        ..id_key()
    };
    let keys: Vec<UniqueKey> =
        relation.map_or_else(|| vec![id_key()], |relation| relation.keys.iter().map(key_of).collect());
    holds_in_each_branch(|branches| {
        let query = Query {
            module,
            steps: &[],
            outer: false,
            branches,
        };
        let mut facts = condition_facts(&query.tables(None, Vec::new()), filter).facts;
        facts.extend(given.iter().cloned());
        keys.iter().any(|key| is_fixed(&facts, key))
    })
}
