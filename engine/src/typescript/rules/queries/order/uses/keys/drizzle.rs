//! `keys/drizzle-keys.mts`: the columns that name one row of a Drizzle table, as its declaration states them.
use super::super::tables::{Listed, listed_answer};
use super::{Fact, Tables, column_key, condition_facts};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{
    call_name, is_function_node, member_name, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::declared::{Answers, Module, exported_constants, imported_from, value_at};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const PRIMARY_KEY: &str = "primaryKey";
const UNIQUE_COLUMN: [&str; 2] = [PRIMARY_KEY, "unique"];
const UNIQUE_BUILDERS: [&str; 2] = ["uniqueIndex", "unique"];
const ALIASES: [&str; 2] = ["alias", "aliasedTable"];
const DECLARED: Tables = Tables {
    module: None,
    passed: Vec::new(),
    depth: 0,
    branches: None,
    within: String::new(),
    wanted: None,
    known: Vec::new(),
};

/// `only` are the conditions of a partial index.
#[derive(Clone, Debug)]
pub struct UniqueKey {
    pub columns: Vec<String>,
    pub only: Vec<Fact>,
    pub primary: bool,
    /// `hasOneNull`: whether two rows with NULL in the same column count as equal, as after `nullsNotDistinct()`.
    pub one_null: bool,
}

/// `ID_KEY`: the key that a table has unless its declaration states another primary key.
pub fn id_key() -> UniqueKey {
    UniqueKey {
        columns: vec!["id".to_string()],
        only: Vec::new(),
        primary: false,
        one_null: false,
    }
}

type FileKeys = Arc<HashMap<String, Vec<UniqueKey>>>;

/// The keys of the tables that a file exports. A schema file often holds every table, so it is read once for all.
static FILES: LazyLock<Answers<PathBuf, FileKeys>> = LazyLock::new(Answers::default);

/// The keys of the tables that a file exports in another way, by the file and the name of the export.
static KEYS: LazyLock<Answers<(PathBuf, String), Vec<UniqueKey>>> = LazyLock::new(Answers::default);

/// The keys of the tables in an object that a file exports.
static LISTED: LazyLock<Listed<Vec<UniqueKey>>> = LazyLock::new(Listed::default);

fn called_on<'s>(node: &Node<'s>) -> Option<Node<'s>> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    callee.node("object")
}

/// `chained`: a node and what each method call of it is called on.
fn chained(node: Node) -> Vec<Node> {
    std::iter::successors(Some(unwrapped(node)), called_on).collect()
}

fn calls_of(node: Node) -> Vec<(Option<String>, Node)> {
    chained(node)
        .into_iter()
        .filter(|link| link.is("CallExpression"))
        .map(|call| (call_name(call), call))
        .collect()
}

fn is_named(name: Option<&str>, names: &[&str]) -> bool {
    name.is_some_and(|name| names.contains(&name))
}

fn column_name(node: Node) -> Option<String> {
    let column = chained(node).pop()?;
    let name = if column.is("MemberExpression") {
        member_name(column)
    } else {
        column.name().map(|name| name.into_owned())
    };
    name.map(|name| column_key(&name))
}

fn key_of(nodes: &[Node], only: Vec<Fact>) -> Option<UniqueKey> {
    let columns: Vec<String> = nodes.iter().map(|node| column_name(*node)).collect::<Option<_>>()?;
    if columns.is_empty() {
        None
    } else {
        Some(UniqueKey {
            columns,
            only,
            primary: false,
            one_null: false,
        })
    }
}

/// The nodes in a literal, or in the literal that a callback returns.
fn literal_nodes<'s>(node: Option<Node<'s>>, kind: &str, field: &str) -> Vec<Node<'s>> {
    let target = node.map(unwrapped);
    let value = if target.is_some_and(is_function_node) {
        target.and_then(returned_expression).map(unwrapped)
    } else {
        target
    };
    value
        .filter(|value| value.is(kind))
        .map(|value| value.nodes(field))
        .unwrap_or_default()
}

fn object_at(node: Option<Node>) -> Vec<Node> {
    literal_nodes(node, "ObjectExpression", "properties")
        .into_iter()
        .filter(|property| property.is("Property"))
        .collect()
}

fn list_at(node: Option<Node>) -> Vec<Node> {
    literal_nodes(node, "ArrayExpression", "elements")
}

fn column_key_of(property: Node) -> Option<UniqueKey> {
    let calls = calls_of(property.node("value")?);
    let has = |names: &[&str]| calls.iter().any(|(name, _)| is_named(name.as_deref(), names));
    let name = static_key(property).filter(|_| has(&UNIQUE_COLUMN))?;
    Some(UniqueKey {
        columns: vec![column_key(&name)],
        only: Vec::new(),
        primary: has(&[PRIMARY_KEY]),
        one_null: false,
    })
}

fn primary_key(call: Node) -> Option<UniqueKey> {
    let arguments = call.nodes("arguments");
    let mut options = object_at(arguments.first().copied()).into_iter();
    let listed = options.find(|property| static_key(*property).as_deref() == Some("columns"));
    let key = key_of(
        &listed.map_or(arguments, |listed| list_at(listed.node("value"))),
        Vec::new(),
    )?;
    Some(UniqueKey { primary: true, ..key })
}

fn unique_key(calls: &[(Option<String>, Node)]) -> Option<UniqueKey> {
    let arguments_of = |wanted: &str| {
        let found = calls.iter().find(|(name, _)| name.as_deref() == Some(wanted));
        found.map(|(_, call)| call.nodes("arguments")).unwrap_or_default()
    };
    let conditions = condition_facts(&DECLARED, arguments_of("where").first().copied());
    let on = arguments_of("on");
    let columns = if on.is_empty() {
        arguments_of("using").into_iter().skip(1).collect()
    } else {
        on
    };
    let one_null = calls
        .iter()
        .any(|(name, _)| name.as_deref() == Some("nullsNotDistinct"));
    key_of(&columns, conditions.facts)
        .filter(|_| conditions.whole)
        .map(|key| UniqueKey { one_null, ..key })
}

fn entry_key(entry: Node) -> Option<UniqueKey> {
    let calls = calls_of(entry);
    let (name, builder) = calls.last()?;
    if name.as_deref() == Some(PRIMARY_KEY) {
        return primary_key(*builder);
    }
    if is_named(name.as_deref(), &UNIQUE_BUILDERS) {
        unique_key(&calls)
    } else {
        None
    }
}

fn declared_keys(table: Node) -> Vec<UniqueKey> {
    let arguments = table.nodes("arguments");
    let argument = |at: usize| arguments.get(at).copied();
    if string_value(argument(0)).is_none() {
        return Vec::new();
    }
    let named = object_at(argument(2))
        .into_iter()
        .filter_map(|property| property.node("value"));
    let entries = list_at(argument(2)).into_iter().chain(named).filter_map(entry_key);
    object_at(argument(1))
        .into_iter()
        .filter_map(column_key_of)
        .chain(entries)
        .collect()
}

fn read_keys(module: Module, table: Node, follow_alias: bool) -> Vec<UniqueKey> {
    let mut keys = Vec::new();
    value_at(module, table, &mut |place, value| {
        let Some(made) = Some(unwrapped(value)).filter(|made| made.is("CallExpression")) else {
            return;
        };
        let alias = follow_alias && !place.imported && is_named(call_name(made).as_deref(), &ALIASES);
        keys = match made.nodes("arguments").first().filter(|_| alias) {
            Some(aliased) => table_keys(place, unwrapped(*aliased), false),
            None => declared_keys(made),
        };
    });
    keys
}

fn file_keys(file: &Path) -> FileKeys {
    let mut tables = HashMap::new();
    exported_constants(file, &mut |_, name, value| {
        if let Some(made) = Some(unwrapped(value)).filter(|made| made.is("CallExpression")) {
            tables.insert(name, declared_keys(made));
        }
    });
    Arc::new(tables)
}

/// The keys of a table by its name, or by its place in an object that lists tables.
fn table_keys(module: Module, table: Node, follow_alias: bool) -> Vec<UniqueKey> {
    let listed = listed_answer(&LISTED, module, table, |place, listed| named_keys(place, listed, true));
    listed.unwrap_or_else(|| named_keys(module, table, follow_alias))
}

fn named_keys(module: Module, table: Node, follow_alias: bool) -> Vec<UniqueKey> {
    let Some((file, name)) = imported_from(module, table) else {
        return read_keys(module, table, follow_alias);
    };
    let tables = FILES.answer(file.clone(), || file_keys(&file));
    tables
        .get(&name)
        .cloned()
        .unwrap_or_else(|| KEYS.answer((file, name), || read_keys(module, table, false)))
}

/// `uniqueKeys`.
pub fn unique_keys(module: Module, table: Option<Node>) -> Vec<UniqueKey> {
    let mut keys = table
        .map(|table| table_keys(module, unwrapped(table), true))
        .unwrap_or_default();
    if !keys.iter().any(|key| key.primary) {
        keys.push(id_key());
    }
    keys
}
