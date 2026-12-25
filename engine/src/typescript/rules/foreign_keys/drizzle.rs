//! `drizzle-tables.mts`: Drizzle `pgTable` foreign keys (`.references(...)`, `foreignKey(...)`) that no index,
//! unique column or primary key starts with.
use crate::typescript::rules::persistence::orm_bindings::{
    names_own_class, object_of, properties_of, static_key_name, value_of,
};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::{definitions, library_binding};
use std::collections::HashMap;

const DRIZZLE: &[&str] = &["drizzle-orm"];
const TABLES: [&str; 1] = ["pgTable"];
const PRIMARY_KEY: &str = "primaryKey";
const KEYED_COLUMN: [&str; 2] = [PRIMARY_KEY, "unique"];
const INDEX_BUILDERS: [&str; 3] = ["index", "uniqueIndex", "unique"];
const KEY_BUILDERS: [&str; 2] = [PRIMARY_KEY, "foreignKey"];
const MODIFIERS: [&str; 5] = ["asc", "desc", "op", "nullsFirst", "nullsLast"];

type Columns = Vec<Option<String>>;

pub struct TableKey<'s> {
    pub node: Node<'s>,
    pub columns: Vec<String>,
}

#[derive(Default)]
struct Facts<'s> {
    indexes: Vec<Columns>,
    foreign_keys: Vec<(Node<'s>, Columns)>,
}

enum Namer {
    Parameter(String),
    Locals(HashMap<String, Option<String>>),
}

impl Namer {
    fn of(parameter: Option<Node>) -> Namer {
        if let Some(name) = parameter
            .filter(|parameter| parameter.is("Identifier"))
            .and_then(|parameter| parameter.name())
        {
            return Namer::Parameter(name.into_owned());
        }
        let properties = parameter
            .filter(|parameter| parameter.is("ObjectPattern"))
            .map(|pattern| pattern.nodes("properties"))
            .unwrap_or_default();
        let mut locals = HashMap::new();
        for property in properties.into_iter().filter(|property| property.is("Property")) {
            if let Some(local) = property
                .node("value")
                .filter(|value| value.is("Identifier"))
                .and_then(|value| value.name())
            {
                locals.insert(local.into_owned(), static_key_name(property));
            }
        }
        Namer::Locals(locals)
    }

    fn name(&self, node: Node) -> Option<String> {
        match self {
            Namer::Parameter(parameter) => {
                let object = node
                    .node("object")
                    .filter(|object| node.is("MemberExpression") && object.is("Identifier"))?;
                if object.name().as_deref() == Some(parameter.as_str()) {
                    static_key_name(node)
                } else {
                    None
                }
            }
            Namer::Locals(locals) => {
                if node.is("Identifier") {
                    locals.get(node.name()?.as_ref()).cloned().flatten()
                } else {
                    None
                }
            }
        }
    }
}

fn is_function(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("ArrowFunctionExpression") || node.is("FunctionExpression"))
}

fn method_name(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(static_key_name)
}

fn method_is(call: Node, names: &[&str]) -> bool {
    method_name(call).is_some_and(|name| names.contains(&name.as_str()))
}

/// `chainOf`: the calls of a builder chain, the first call first.
fn chain_of(expression: Option<Node>) -> Vec<Node> {
    let mut calls = Vec::new();
    let mut next = expression;
    while let Some(node) = next.filter(|node| node.is("CallExpression")) {
        calls.push(node);
        next = node
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"));
    }
    calls.reverse();
    calls
}

fn returned(callback: Node) -> Option<Node> {
    let body = callback.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    body.nodes("body")
        .into_iter()
        .find(|statement| statement.is("ReturnStatement"))
        .and_then(|statement| statement.node("argument"))
}

fn columns_of(nodes: &[Option<Node>], namer: &Namer) -> Columns {
    nodes
        .iter()
        .map(|node| {
            let base = chain_of(*node).into_iter().next();
            let modified = base
                .filter(|base| method_is(*base, &MODIFIERS))
                .and_then(|base| base.node("callee"))
                .and_then(|callee| callee.node("object"));
            modified.or(*node).and_then(|unwrapped| namer.name(unwrapped))
        })
        .collect()
}

fn is_leading_cover(index: &Columns, columns: &[String]) -> bool {
    let lead = &index[..columns.len().min(index.len())];
    columns
        .iter()
        .all(|column| lead.iter().any(|entry| entry.as_deref() == Some(column.as_str())))
}

struct Tables<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
}

impl<'s> Tables<'_, '_, 's> {
    fn maybe_value(&self, node: Option<Node<'s>>) -> Option<Node<'s>> {
        node.map(|node| value_of(self.scopes, node))
    }

    fn imported_name(&self, callee: Option<Node<'s>>) -> Option<String> {
        let callee = callee?;
        let member = callee.is("MemberExpression").then_some(callee);
        let base = match member {
            Some(member) => member.node("object")?,
            None => callee,
        };
        if !base.is("Identifier") || names_own_class(base) {
            return None;
        }
        let binding = library_binding(self.scopes, base, DRIZZLE)?;
        match member {
            None => binding.name.or_else(|| base.name().map(|name| name.into_owned())),
            Some(member) => {
                if binding.name.is_none() {
                    static_key_name(member)
                } else {
                    None
                }
            }
        }
    }

    /// `initializer(variableOf(...))`: the initializer of a name with one plain variable declaration.
    fn initializer(&self, identifier: Node<'s>) -> Option<Node<'s>> {
        let found = definitions(self.scopes, identifier)?;
        let [definition] = found.as_slice() else { return None };
        let plain =
            definition.kind == DefKind::Variable && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
        if plain { definition.node.node("init") } else { None }
    }

    fn created_by(&self, node: Option<Node<'s>>, name: &str) -> bool {
        let created = match node {
            Some(node) if node.is("Identifier") => self.initializer(node),
            _ => node,
        };
        created
            .filter(|created| created.is("CallExpression"))
            .is_some_and(|created| self.imported_name(created.node("callee")).as_deref() == Some(name))
    }

    fn is_table(&self, call: Node<'s>) -> bool {
        let callee = call.node("callee");
        if self
            .imported_name(callee)
            .is_some_and(|name| TABLES.contains(&name.as_str()))
            || self.created_by(callee, "pgTableCreator")
        {
            return true;
        }
        callee.is_some_and(|callee| {
            callee.is("MemberExpression")
                && static_key_name(callee).as_deref() == Some("table")
                && self.created_by(callee.node("object"), "pgSchema")
        })
    }

    fn listed_columns(&self, call: Node<'s>, namer: &Namer) -> Columns {
        let first = call.list("arguments").first().copied().flatten();
        let options = properties_of(self.scopes, object_of(self.scopes, first)).get("columns");
        let listed = self.maybe_value(options.and_then(|options| options.node("value")));
        match listed {
            Some(listed) if listed.is("ArrayExpression") => columns_of(&listed.list("elements"), namer),
            _ => columns_of(&call.list("arguments"), namer),
        }
    }

    fn builder_facts(&self, expression: Option<Node<'s>>, namer: &Namer) -> Facts<'s> {
        let chain = chain_of(expression);
        let Some((first, rest)) = chain.split_first() else {
            return Facts::default();
        };
        let builder = self.imported_name(first.node("callee"));
        let is = |names: &[&str]| builder.as_deref().is_some_and(|builder| names.contains(&builder));
        if is(&INDEX_BUILDERS) {
            if rest.iter().any(|call| method_name(*call).as_deref() == Some("where")) {
                return Facts::default();
            }
            let on = rest.iter().find(|call| method_name(**call).as_deref() == Some("on"));
            let using = rest.iter().find(|call| method_name(**call).as_deref() == Some("using"));
            let listed = match (on, using) {
                (Some(on), _) => on.list("arguments"),
                (None, Some(using)) => using.list("arguments").into_iter().skip(1).collect(),
                (None, None) => Vec::new(),
            };
            return Facts {
                indexes: vec![columns_of(&listed, namer)],
                foreign_keys: Vec::new(),
            };
        }
        if !is(&KEY_BUILDERS) {
            return Facts::default();
        }
        let columns = self.listed_columns(*first, namer);
        if builder.as_deref() == Some(PRIMARY_KEY) {
            Facts {
                indexes: vec![columns],
                foreign_keys: Vec::new(),
            }
        } else {
            Facts {
                indexes: Vec::new(),
                foreign_keys: vec![(*first, columns)],
            }
        }
    }

    fn extra_entries(&self, config: Option<Node<'s>>) -> Vec<Facts<'s>> {
        let Some(callback) = self.maybe_value(config).filter(|callback| is_function(Some(*callback))) else {
            return Vec::new();
        };
        let namer = Namer::of(callback.list("params").first().copied().flatten());
        let body = returned(callback);
        let mut entries: Vec<Option<Node>> = body
            .filter(|body| body.is("ArrayExpression"))
            .map(|body| body.list("elements"))
            .unwrap_or_default();
        if let Some(object) = body.filter(|body| body.is("ObjectExpression")) {
            entries.extend(
                properties_of(self.scopes, Some(object))
                    .values()
                    .map(|property| property.node("value")),
            );
        }
        entries
            .into_iter()
            .map(|node| self.builder_facts(node, &namer))
            .collect()
    }

    fn column_facts(&self, columns: Option<Node<'s>>) -> Vec<Facts<'s>> {
        let value = self.maybe_value(columns);
        let object = if is_function(value) {
            value.and_then(returned)
        } else {
            value
        };
        let properties = properties_of(self.scopes, object_of(self.scopes, object));
        let mut found = Vec::new();
        for property in properties.values() {
            let Some(name) = static_key_name(property) else {
                continue;
            };
            let chain = chain_of(property.node("value"));
            if chain.iter().any(|call| method_is(*call, &KEYED_COLUMN)) {
                found.push(Facts {
                    indexes: vec![vec![Some(name)]],
                    foreign_keys: Vec::new(),
                });
            } else if let Some(references) = chain
                .iter()
                .find(|call| method_name(**call).as_deref() == Some("references"))
            {
                found.push(Facts {
                    indexes: Vec::new(),
                    foreign_keys: vec![(*references, vec![Some(name)])],
                });
            }
        }
        found
    }
}

/// `unindexedTableKeys`: the foreign keys of a table that no index, unique column or primary key starts with.
pub fn unindexed_table_keys<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Vec<TableKey<'s>> {
    let tables = Tables { scopes };
    if !tables.is_table(call) {
        return Vec::new();
    }
    let arguments = call.list("arguments");
    let argument = |at: usize| arguments.get(at).copied().flatten();
    let mut facts = tables.column_facts(argument(1));
    facts.extend(tables.extra_entries(argument(2)));
    let indexes: Vec<&Columns> = facts.iter().flat_map(|fact| fact.indexes.iter()).collect();
    let mut found = Vec::new();
    for (node, keys) in facts.iter().flat_map(|fact| fact.foreign_keys.iter()) {
        let named: Option<Vec<String>> = keys
            .iter()
            .map(|key| key.clone().filter(|key| !key.is_empty()))
            .collect();
        let Some(named) = named else { continue };
        if !indexes.iter().any(|index| is_leading_cover(index, &named)) {
            found.push(TableKey {
                node: *node,
                columns: named,
            });
        }
    }
    found
}
