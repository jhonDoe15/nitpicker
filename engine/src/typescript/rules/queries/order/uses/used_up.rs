//! `used-up-batch.mts`: the ids of the rows go to a delete or an update of the same table, and the rows go nowhere.
use super::filters::{Filtered, changes_filter};
use super::{first_argument, is_text_in, later_references, named, tables};
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::chains::{Step, chain_steps, next_step, outermost_call};
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{call_name, is_function_node, member_name, static_key, unwrapped};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Rows,
    Row,
    Ids,
    Id,
}

#[derive(Clone, Copy)]
struct Held<'s> {
    node: Node<'s>,
    mode: Mode,
}

/// The query, whether it takes one row, and the table it reads.
pub struct Page<'s> {
    pub query: Node<'s>,
    pub filtered: Filtered<'s>,
    pub table: Option<String>,
    pub single: bool,
}

struct Batch<'b, 'c, 'a, 's> {
    module: &'b ModuleScope<'c, 'a, 's>,
    filtered: &'b Filtered<'s>,
    table: String,
    home: Option<Node<'s>>,
}

const UPDATES: [&str; 4] = ["update", "updateMany", "updateManyAndReturn", "updateTable"];
const LOOPS: [&str; 3] = ["DoWhileStatement", "ForStatement", "WhileStatement"];
const TABLE_WRITES: [&str; 2] = ["deleteFrom", "updateTable"];
const NAMED_WRITES: [&str; 2] = ["delete", "update"];
const MODEL_WRITES: [&str; 8] = [
    "delete",
    "deleteMany",
    "del",
    "destroy",
    "softDelete",
    "update",
    "updateMany",
    "updateManyAndReturn",
];
const ENTITY_WRITES: [&str; 2] = ["remove", "softRemove"];
const PLAIN_FACTS: [&str; 2] = ["length", "id"];
const VALUE_HOLDERS: [&str; 6] = [
    "ArrayExpression",
    "AwaitExpression",
    "LogicalExpression",
    "ObjectExpression",
    "Property",
    "SpreadElement",
];

static OTHER_ROWS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:data|set|create|values|ne|\$ne|\$nin|not|not[A-Z][0-9A-Za-z_]*|whereNot[0-9A-Za-z_]*|NOT|Not)$")
        .expect("pattern")
});
static ID_SELECTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)id(?-u:\b)").expect("pattern"));

fn element_of(mode: Mode) -> Mode {
    match mode {
        Mode::Rows | Mode::Row => Mode::Row,
        Mode::Ids | Mode::Id => Mode::Id,
    }
}

fn written_tables<'s>(step: &Step<'s>, steps: &[Step<'s>], mode: Mode) -> Vec<Node<'s>> {
    let root = tables::repository_of(step.object).unwrap_or_else(|| chain_steps(step.object).root);
    if matches!(mode, Mode::Rows | Mode::Row) {
        return if named(step, &ENTITY_WRITES) {
            vec![root]
        } else {
            Vec::new()
        };
    }
    let filtered = named(step, &NAMED_WRITES) && steps.iter().any(|other| named(other, &["where"]));
    let table = first_argument(step.call).filter(|_| filtered || named(step, &TABLE_WRITES));
    table
        .into_iter()
        .chain(Some(root).filter(|_| named(step, &MODEL_WRITES)))
        .collect()
}

/// `writeOf`: the steps of the write to the table that `call` belongs to, and the place of the writing step.
fn write_of<'s>(call: Node<'s>, table: &str, mode: Mode) -> Option<(usize, Vec<Step<'s>>)> {
    let steps = chain_steps(outermost_call(call)).steps;
    let writes = |step: &Step<'s>| {
        written_tables(step, &steps, mode)
            .into_iter()
            .any(|written| tables::table_name(Some(written)).as_deref() == Some(table))
    };
    let at = steps.iter().position(writes)?;
    Some((at, steps))
}

fn takes_other_rows(call: Node) -> bool {
    call_name(call).is_some_and(|name| OTHER_ROWS.is_match(&name))
        || call
            .nodes("arguments")
            .into_iter()
            .any(|argument| is_text_in(Some(argument), &["not in", "!=", "<>"]))
}

/// `isNewData`: the argument of an `update` whose rows a `where` step picks.
fn is_new_data(call: Node) -> bool {
    let steps = chain_steps(outermost_call(call)).steps;
    steps.iter().any(|step| step.call == call && named(step, &["update"]))
        && steps
            .iter()
            .any(|step| step.name.as_deref().is_some_and(|name| name.starts_with("where")))
}

fn is_excluded(node: Node) -> bool {
    node.kind().ends_with("Statement")
        || node.is("VariableDeclarator")
        || (node.is("Property") && static_key(node).is_some_and(|key| OTHER_ROWS.is_match(&key)))
        || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!"))
        || (node.is("CallExpression") && takes_other_rows(node))
}

fn is_consumed<'s>(batch: &Batch<'_, '_, '_, 's>, held: Held<'s>) -> bool {
    let mut child = held.node;
    while let Some(parent) = child.parent().filter(|parent| !is_excluded(*parent)) {
        let argument = parent.is("CallExpression") && parent.node("callee") != Some(child);
        if let Some((at, steps)) = if argument {
            write_of(parent, &batch.table, held.mode)
        } else {
            None
        } {
            let uses_up =
                || !named(&steps[at], &UPDATES) || changes_filter(batch.module, batch.filtered, &steps[at], &steps);
            return !is_new_data(parent) && uses_up();
        }
        child = parent;
    }
    false
}

fn maps_to_id(callback: Option<Node>) -> bool {
    let returned = callback
        .filter(|callback| is_function_node(*callback))
        .and_then(returned_expression)
        .map(unwrapped);
    returned.is_some_and(|returned| {
        if returned.is("MemberExpression") {
            member_name(returned).as_deref() == Some("id")
        } else {
            is_identifier(Some(returned), "id")
        }
    })
}

fn holds_value(parent: Node, child: Node) -> bool {
    match parent.kind() {
        "MemberExpression" => {
            parent.node("object") == Some(child)
                && !member_name(parent).is_some_and(|name| PLAIN_FACTS.contains(&name.as_str()))
        }
        "CallExpression" => parent.node("callee") == Some(child) && !maps_to_id(first_argument(parent)),
        "ConditionalExpression" => parent.node("test") != Some(child),
        kind => VALUE_HOLDERS.contains(&kind) || outer_of(child) != child,
    }
}

fn is_returned(batch: &Batch, held: Held) -> bool {
    let mut child = held.node;
    while let Some(parent) = child.parent() {
        if parent.is("ReturnStatement") || parent.is("YieldExpression") {
            return parent.ancestors().find(|ancestor| is_function_node(*ancestor)) == batch.home;
        }
        if is_function_node(parent) {
            return Some(parent) == batch.home;
        }
        if !holds_value(parent, child) {
            return false;
        }
        child = parent;
    }
    false
}

fn pattern_held<'s>(scopes: &Scopes<'_, 's>, pattern: Option<Node<'s>>, mode: Mode) -> Vec<Held<'s>> {
    let mut found = Vec::new();
    let mut pending: Vec<(Node, Mode)> = pattern.into_iter().map(|pattern| (pattern, mode)).collect();
    while let Some((pattern, mode)) = pending.pop() {
        match pattern.kind() {
            "Identifier" => found.extend(later_references(scopes, pattern).into_iter().map(|reference| Held {
                node: reference.identifier,
                mode,
            })),
            "ArrayPattern" => pending.extend(
                pattern
                    .nodes("elements")
                    .into_iter()
                    .map(|element| (element, element_of(mode))),
            ),
            "ObjectPattern" if mode == Mode::Row => {
                let id = pattern
                    .nodes("properties")
                    .into_iter()
                    .find(|property| static_key(*property).as_deref() == Some("id"));
                pending.extend(id.and_then(|id| id.node("value")).map(|value| (value, Mode::Id)));
            }
            _ => {}
        }
    }
    found
}

fn callback_held<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>, mode: Mode) -> Vec<Held<'s>> {
    let Some(callback) = first_argument(call).filter(|callback| is_function_node(*callback)) else {
        return Vec::new();
    };
    let mut held = pattern_held(scopes, callback.nodes("params").first().copied(), element_of(mode));
    if mode == Mode::Rows && maps_to_id(Some(callback)) {
        held.push(Held {
            node: call,
            mode: Mode::Ids,
        });
    }
    held
}

fn member_held<'s>(scopes: &Scopes<'_, 's>, member: Node<'s>, held: Held<'s>) -> Vec<Held<'s>> {
    if held.mode == Mode::Row {
        return if member_name(member).as_deref() == Some("id") {
            vec![Held {
                node: member,
                mode: Mode::Id,
            }]
        } else {
            Vec::new()
        };
    }
    if member.flag("computed") {
        return vec![Held {
            node: member,
            mode: element_of(held.mode),
        }];
    }
    next_step(held.node)
        .map(|call| callback_held(scopes, call, held.mode))
        .unwrap_or_default()
}

fn next_held<'s>(scopes: &Scopes<'_, 's>, held: Held<'s>) -> Vec<Held<'s>> {
    let site = outer_of(held.node);
    let Some(parent) = site.parent() else { return Vec::new() };
    match parent.kind() {
        "AwaitExpression" => vec![Held { node: parent, ..held }],
        "VariableDeclarator" if parent.node("init") == Some(site) => pattern_held(scopes, parent.node("id"), held.mode),
        "ForOfStatement" if parent.node("right") == Some(site) => {
            let declaration = parent.node("left").filter(|left| left.is("VariableDeclaration"));
            let element = declaration.and_then(|declaration| {
                declaration
                    .nodes("declarations")
                    .first()
                    .and_then(|declarator| declarator.node("id"))
            });
            pattern_held(scopes, element, element_of(held.mode))
        }
        "MemberExpression" if parent.node("object") == Some(site) => member_held(scopes, parent, held),
        _ => Vec::new(),
    }
}

fn starts_of<'s>(module: &ModuleScope<'_, '_, 's>, query: Node<'s>) -> Vec<Held<'s>> {
    let steps = chain_steps(query).steps;
    let ids = Held {
        node: query,
        mode: Mode::Ids,
    };
    if steps.last().is_some_and(|step| named(step, &["pluck"])) {
        return vec![ids];
    }
    let selected: Vec<Node> = steps
        .iter()
        .filter(|step| named(step, &["select"]))
        .flat_map(|step| step.call.nodes("arguments"))
        .collect();
    let mut starts = vec![Held {
        node: query,
        mode: Mode::Rows,
    }];
    if let [only] = selected.as_slice()
        && ID_SELECTION.is_match(module.source(*only))
    {
        starts.push(ids);
    }
    starts
}

fn function_around(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| is_function_node(*ancestor))
}

/// `homeOf`: the function around the query, or around the write when the query stands in a condition callback of it.
fn home_of<'s>(query: Node<'s>, table: &str) -> Option<Node<'s>> {
    let home = function_around(query);
    let condition = home
        .and_then(|home| home.parent())
        .filter(|call| call.is("CallExpression") && write_of(*call, table, Mode::Ids).is_some());
    condition.map_or(home, function_around)
}

fn is_repeated(query: Node) -> bool {
    query
        .ancestors()
        .take_while(|ancestor| !is_function_node(*ancestor))
        .any(|ancestor| LOOPS.contains(&ancestor.kind()))
}

/// `isUsedUpBatch`.
pub fn is_used_up_batch<'s>(module: &ModuleScope<'_, '_, 's>, page: Page<'s>) -> bool {
    let Page {
        query,
        filtered,
        table,
        single,
    } = page;
    let Some(table) = table.filter(|_| !single || is_repeated(query)) else {
        return false;
    };
    let batch = Batch {
        module,
        filtered: &filtered,
        home: home_of(query, &table),
        table,
    };
    let mut pending = starts_of(module, query);
    let mut consumed = false;
    while let Some(held) = pending.pop() {
        if matches!(held.mode, Mode::Rows | Mode::Row) && is_returned(&batch, held) {
            return false;
        }
        consumed = consumed || is_consumed(&batch, held);
        pending.extend(next_held(module.scopes, held));
    }
    consumed
}
