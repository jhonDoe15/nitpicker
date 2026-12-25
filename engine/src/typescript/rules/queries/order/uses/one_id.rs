//! `one-id.mts`: the filter of a query compares the `id` column of its table with one value.
use super::{first_argument, is_text_in, named, tables};
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::queries::chains::{QueryChain, Step};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{call_name, is_function_node, member_name, resolve_constant, static_key, string_value, unwrapped};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const COLUMN_CALLS: [&str; 4] = ["ref", "col", "column", "raw"];
const LIST_OPERATORS: [&str; 14] = [
    "Any", "ArrayOverlap", "Between", "ILike", "In", "IsNull", "LessThan", "LessThanOrEqual", "Like", "MoreThan", "MoreThanOrEqual", "Not", "Or", "Raw",
];
const EQUAL_KEYS: [&str; 3] = ["equals", "$eq", "eq"];
const ALTERNATIVE_STEPS: [&str; 3] = ["union", "intersect", "except"];

static COLUMN_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:([0-9A-Za-z_.]+)\.)?([0-9A-Za-z_]+)$").expect("pattern"));
static ID_TEXT: LazyLock<Regex> = LazyLock::new(|| {
    let source = r"^{s}*(?:({w}+)\.)?id{s}*={s}*(?::{w}+|\?|\$[0-9]+|'[^']*'|[0-9]+){s}*$";
    Regex::new(&source.replace("{s}", r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]").replace("{w}", "[0-9A-Za-z_]")).expect("pattern")
});
static OR_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:or|OR)(?-u:\b)").expect("pattern"));
static AND_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:and|AND)(?-u:\b)").expect("pattern"));

struct Column {
    owner: Option<String>,
    name: Option<String>,
}

struct Tables<'m, 'c, 'a, 's> {
    module: &'m ModuleScope<'c, 'a, 's>,
    wanted: Option<String>,
    known: Vec<Option<String>>,
}

/// What a condition says: the id is fixed, or it depends on these parts, one of which must fix it.
enum Parts<'s> {
    Fixed,
    AnyOf(Vec<Node<'s>>),
}

fn fixed<'s>(is_fixed: bool) -> Parts<'s> {
    if is_fixed { Parts::Fixed } else { Parts::AnyOf(Vec::new()) }
}

fn column_of(module: &ModuleScope, node: Option<Node>) -> Option<Column> {
    let target = unwrapped(node?);
    if let Some(text) = string_value(Some(target)) {
        let found = COLUMN_TEXT.captures(&text)?;
        return Some(Column { owner: found.get(1).map(|owner| owner.as_str().to_string()), name: found.get(2).map(|name| name.as_str().to_string()) });
    }
    let object = target.node("object").filter(|_| target.is("MemberExpression"))?;
    Some(Column { owner: Some(module.source(unwrapped(object)).to_string()), name: member_name(target) })
}

fn is_owned_by(owner: Option<&str>, wanted: Option<&str>) -> bool {
    owner.is_none() || wanted.is_none() || owner == wanted
}

fn listed(node: Node) -> Vec<Node> {
    let target = unwrapped(node);
    if target.is("ArrayExpression") { target.nodes("elements") } else { vec![target] }
}

impl<'s> Tables<'_, '_, '_, 's> {
    fn is_id(&self, node: Option<Node>) -> bool {
        column_of(self.module, node).is_some_and(|column| column.name.as_deref() == Some("id") && is_owned_by(column.owner.as_deref(), self.wanted.as_deref()))
    }

    fn is_value(&self, node: Option<Node>) -> bool {
        let Some(target) = node.map(unwrapped).filter(|target| !target.is("ArrayExpression")) else { return false };
        if target.is("CallExpression") {
            return call_name(target).is_none_or(|name| !COLUMN_CALLS.contains(&name.as_str()) && !LIST_OPERATORS.contains(&name.as_str()));
        }
        let object = target.node("object").filter(|_| target.is("MemberExpression"));
        !object.is_some_and(|object| self.known.iter().any(|known| known.as_deref() == Some(self.module.source(unwrapped(object)))))
    }

    fn is_id_equality(&self, arguments: &[Node]) -> bool {
        let (left, right) = (arguments.first().copied(), arguments.get(1).copied());
        (self.is_id(left) && self.is_value(right)) || (self.is_id(right) && self.is_value(left))
    }

    fn is_id_text(&self, text: &str) -> bool {
        !OR_TEXT.is_match(text)
            && AND_TEXT.split(text).any(|part| ID_TEXT.captures(part).is_some_and(|found| is_owned_by(found.get(1).map(|owner| owner.as_str()), self.wanted.as_deref())))
    }

    fn is_id_comparison(&self, arguments: &[Node]) -> bool {
        let [column, operator, value] = arguments else { return false };
        is_text_in(Some(*operator), &["=", "=="]) && self.is_id(Some(*column)) && self.is_value(Some(*value))
    }

    fn is_id_value(&self, value: Option<Node>) -> bool {
        let Some(target) = value.map(unwrapped).filter(|target| target.is("ObjectExpression")) else { return self.is_value(value) };
        let properties = target.nodes("properties");
        let [only] = properties.as_slice() else { return false };
        only.is("Property") && static_key(*only).is_some_and(|key| EQUAL_KEYS.contains(&key.as_str())) && self.is_value(only.node("value"))
    }

    fn object_parts(&self, object: Node<'s>) -> Parts<'s> {
        let properties = object.nodes("properties");
        let after_spread = properties.iter().rposition(|property| property.is("SpreadElement")).map_or(0, |index| index + 1);
        let mut parts = Vec::new();
        for property in properties[after_spread..].iter().filter(|property| property.is("Property")) {
            let key = static_key(*property);
            if (key.as_deref() == Some("id") || self.is_id(property.node("key"))) && self.is_id_value(property.node("value")) {
                return Parts::Fixed;
            }
            if key.as_deref() == Some("AND") {
                parts.extend(property.node("value").map(listed).unwrap_or_default());
            }
        }
        Parts::AnyOf(parts)
    }

    fn call_parts(&self, call: Node<'s>) -> Parts<'s> {
        let name = call_name(call);
        let arguments = call.nodes("arguments");
        if name.as_deref() == Some("and") {
            return Parts::AnyOf(arguments.into_iter().flat_map(listed).collect());
        }
        fixed((name.as_deref() == Some("eq") && self.is_id_equality(&arguments)) || self.is_id_comparison(&arguments))
    }

    fn condition_parts(&self, node: Node<'s>) -> Parts<'s> {
        let scopes = self.module.scopes;
        if let Some(argument) = node.node("argument").filter(|_| node.is("SpreadElement")) {
            return Parts::AnyOf(listed(resolve_constant(scopes, Some(argument)).unwrap_or(argument)));
        }
        let target = unwrapped(resolve_constant(scopes, Some(node)).unwrap_or(node));
        if let Some(text) = string_value(Some(target)) {
            return fixed(self.is_id_text(&text));
        }
        if is_function_node(target) {
            return Parts::AnyOf(returned_expression(target).into_iter().collect());
        }
        match target.kind() {
            "ObjectExpression" => self.object_parts(target),
            "CallExpression" => self.call_parts(target),
            _ => fixed(false),
        }
    }

    fn fixes_id(&self, condition: Option<Node>) -> bool {
        let mut pending: Vec<Node> = condition.into_iter().collect();
        let mut read = Vec::new();
        while let Some(node) = pending.pop() {
            if read.contains(&node) {
                continue;
            }
            read.push(node);
            match self.condition_parts(node) {
                Parts::Fixed => return true,
                Parts::AnyOf(parts) => pending.extend(parts),
            }
        }
        false
    }

    fn where_fixes_id(&self, step: &Step) -> bool {
        let arguments = step.call.nodes("arguments");
        if let [column, value] = arguments.as_slice()
            && column_of(self.module, Some(*column)).is_some()
        {
            return self.is_id(Some(*column)) && self.is_value(Some(*value));
        }
        self.is_id_comparison(&arguments) || self.fixes_id(arguments.first().copied())
    }
}

/// `joinsOneRow`: the join compares the `id` of the joined table, so it adds no rows.
fn joins_one_row(module: &ModuleScope, step: &Step) -> bool {
    let arguments = step.call.nodes("arguments");
    let Some(wanted) = tables::table_label(module, arguments.first().copied()) else { return false };
    let joined = Tables { module, wanted: Some(wanted), known: Vec::new() };
    arguments.iter().skip(1).any(|condition| match column_of(module, Some(*condition)) {
        Some(column) => column.name.as_deref() == Some("id") && column.owner == joined.wanted,
        None => joined.fixes_id(Some(*condition)),
    })
}

fn is_join(step: &Step) -> bool {
    step.name.as_deref().is_some_and(|name| name.to_ascii_lowercase().contains("join"))
}

fn is_alternative(step: &Step) -> bool {
    step.name.as_deref().is_some_and(|name| (name.starts_with("or") && !name.starts_with("order")) || ALTERNATIVE_STEPS.iter().any(|start| name.starts_with(start)))
}

/// `chainFixesId`.
pub fn chain_fixes_id(module: &ModuleScope, chain: &QueryChain) -> bool {
    let steps = &chain.steps;
    let joins: Vec<&Step> = steps.iter().filter(|step| is_join(step)).collect();
    let wanted = tables::queried_label(module, steps, chain.root);
    let known = std::iter::once(wanted.clone()).chain(joins.iter().map(|join| tables::table_label(module, first_argument(join.call)))).collect();
    let takes_entities = steps.iter().any(|step| named(step, &["take"]));
    let filtered = Tables { module, wanted, known };
    !steps.iter().any(is_alternative)
        && (takes_entities || joins.iter().all(|join| joins_one_row(module, join)))
        && steps.iter().any(|step| named(step, &["where", "andWhere"]) && filtered.where_fixes_id(step))
}

/// `optionsFixId`.
pub fn options_fix_id(module: &ModuleScope, filter: Option<Node>) -> bool {
    Tables { module, wanted: None, known: Vec::new() }.fixes_id(filter)
}
