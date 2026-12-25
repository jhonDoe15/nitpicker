//! `keys/filter-facts.mts`: the columns that the conditions of a filter compare with values.
use super::branches::chosen;
use super::helper::read_helper;
use super::sql::{sql_facts, text_facts};
use super::{Fact, Kind, Tables, column_key};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::queries::order::uses::{first_argument, is_text_in};
use crate::typescript::rules::security_values::{call_name, is_function_node, static_key, string_value, unwrapped};
use crate::typescript::rules::support::view::Node;

const EQUAL_KEYS: [&str; 3] = ["equals", "$eq", "eq"];

struct Reading<'s> {
    facts: Vec<Fact>,
    parts: Vec<Node<'s>>,
    whole: bool,
}

/// `isWhole`: whether every condition was understood.
pub struct Conditions {
    pub facts: Vec<Fact>,
    pub whole: bool,
}

fn of_facts<'s>(facts: Vec<Fact>) -> Reading<'s> {
    Reading {
        whole: !facts.is_empty(),
        facts,
        parts: Vec::new(),
    }
}

fn of_parts(parts: Vec<Node>) -> Reading {
    Reading {
        facts: Vec::new(),
        whole: !parts.is_empty(),
        parts,
    }
}

/// `excludedFacts`.
fn excluded(fact: Fact) -> Fact {
    Fact {
        kind: Kind::NoneOf,
        ..fact
    }
}

fn listed(node: Node) -> Vec<Node> {
    let target = unwrapped(node);
    if target.is("ArrayExpression") {
        target.nodes("elements")
    } else {
        vec![target]
    }
}

/// `comparedValue`: the value itself, or the one in `{ equals: value }`.
fn compared_value(value: Node) -> Option<Node> {
    let target = unwrapped(value);
    if !target.is("ObjectExpression") {
        return Some(target);
    }
    let properties = target.nodes("properties");
    let [only] = properties.as_slice() else { return None };
    let equal = only.is("Property") && static_key(*only).is_some_and(|key| EQUAL_KEYS.contains(&key.as_str()));
    only.node("value").filter(|_| equal)
}

/// `comparisonFacts`: `(column, '=', value)`.
pub fn comparison_facts<'s>(tables: &Tables<'_, '_, 's>, arguments: &[Node<'s>]) -> Option<Fact> {
    let [column, operator, value] = arguments else {
        return None;
    };
    if is_text_in(Some(*operator), &["=", "=="]) {
        tables.value_fact(Some(*column), Some(*value))
    } else {
        None
    }
}

impl<'s> Tables<'_, '_, 's> {
    fn equality_facts(&self, arguments: &[Node<'s>]) -> Vec<Fact> {
        let (left, right) = (arguments.first().copied(), arguments.get(1).copied());
        let sides = [(left, right), (right, left)].into_iter();
        let columns = sides.filter(|(column, _)| string_value(column.map(unwrapped)).is_none());
        columns
            .filter_map(|(column, value)| self.value_fact(column, value))
            .collect()
    }

    fn list_fact(&self, arguments: &[Node<'s>]) -> Option<Fact> {
        let column = arguments.first().copied();
        let name = self.own_column(column)?;
        let elements = Some(self.resolved(*arguments.get(1)?))
            .filter(|list| list.is("ArrayExpression"))?
            .list("elements");
        if let [Some(only)] = elements.as_slice()
            && !only.is("SpreadElement")
        {
            return self.value_fact(column, Some(*only));
        }
        let texts: Vec<String> = elements.iter().flat_map(|element| self.value_texts(*element)).collect();
        Some(Fact {
            column: name,
            kind: Kind::Listed,
            texts: if texts.len() == elements.len() {
                texts
            } else {
                Vec::new()
            },
        })
    }

    /// `hasElement`: an empty list leaves nothing out, not even null.
    fn has_element(&self, arguments: &[Node<'s>]) -> bool {
        let list = arguments.get(1).map(|list| self.resolved(*list));
        list.is_some_and(|list| {
            list.nodes("elements")
                .iter()
                .any(|element| !element.is("SpreadElement"))
        })
    }

    fn named_facts(&self, call: Node<'s>) -> Vec<Fact> {
        let name = call_name(call);
        let arguments = call.nodes("arguments");
        let nullity = |kind: Kind| {
            self.own_column(first_argument(call)).map(|column| Fact {
                column,
                kind,
                texts: Vec::new(),
            })
        };
        let fact = match name.as_deref() {
            Some("eq") => return self.equality_facts(&arguments),
            Some("isNull") => nullity(Kind::Null),
            Some("isNotNull") => nullity(Kind::Set),
            Some("inArray") => self.list_fact(&arguments),
            Some("notInArray") => self
                .list_fact(&arguments)
                .filter(|_| self.has_element(&arguments))
                .map(excluded),
            Some("ne") => self
                .value_fact(arguments.first().copied(), arguments.get(1).copied())
                .map(excluded),
            _ => comparison_facts(self, &arguments),
        };
        fact.into_iter().collect()
    }

    fn property_fact(&self, property: Node<'s>) -> Option<Fact> {
        let key = property
            .node("key")
            .filter(|key| property.flag("computed") || !key.is("Identifier"));
        let column = self
            .own_column(key)
            .or_else(|| static_key(property).map(|key| column_key(&key)))?;
        let value = property.node("value").and_then(compared_value);
        let fixed = self.is_value(value) && !value.is_some_and(|value| self.is_optional(value));
        if fixed {
            Some(Fact {
                column,
                kind: Kind::Value,
                texts: self.value_texts(value),
            })
        } else {
            None
        }
    }

    fn object_reading(&self, object: Node<'s>) -> Reading<'s> {
        let properties = object.nodes("properties");
        let after_spread = properties
            .iter()
            .rposition(|property| property.is("SpreadElement"))
            .map_or(0, |index| index + 1);
        let own: Vec<Node> = properties[after_spread..]
            .iter()
            .copied()
            .filter(|property| property.is("Property"))
            .collect();
        let all = own
            .iter()
            .filter(|property| static_key(**property).as_deref() == Some("AND"));
        Reading {
            facts: own
                .iter()
                .filter_map(|property| self.property_fact(*property))
                .collect(),
            parts: all
                .filter_map(|property| property.node("value"))
                .flat_map(listed)
                .collect(),
            whole: false,
        }
    }

    /// `flagFacts`: a boolean column by itself.
    fn flag_fact(&self, target: Node) -> Option<Fact> {
        let column = self
            .column_of(Some(target))
            .filter(|column| column.owner.is_some() && column.owner == self.wanted)?;
        Some(Fact {
            column: column_key(&column.name?),
            kind: Kind::Value,
            texts: vec!["true".to_string()],
        })
    }

    fn template_reading(&self, target: Node<'s>) -> Reading<'s> {
        let named = target.node("tag").and_then(|tag| tag.name()).as_deref() == Some("sql");
        let Some(template) = target.node("quasi").filter(|_| named) else {
            return of_facts(Vec::new());
        };
        let read = sql_facts(self, template);
        Reading {
            facts: read.facts,
            parts: Vec::new(),
            whole: read.whole,
        }
    }

    fn reading(&self, node: Node<'s>) -> Reading<'s> {
        if let Some(argument) = node.node("argument").filter(|_| node.is("SpreadElement")) {
            return of_parts(chosen(self, argument).map(listed).unwrap_or_default());
        }
        let Some(target) = chosen(self, node) else {
            return of_parts(Vec::new());
        };
        if let Some(text) = string_value(Some(target)) {
            return of_facts(text_facts(self, &text));
        }
        if is_function_node(target) {
            return of_parts(returned_expression(target).into_iter().collect());
        }
        match target.kind() {
            "TaggedTemplateExpression" => self.template_reading(target),
            "ObjectExpression" => self.object_reading(target),
            "CallExpression" if call_name(target).as_deref() == Some("and") => {
                of_parts(target.nodes("arguments").into_iter().flat_map(listed).collect())
            }
            "CallExpression" => {
                match read_helper(self, target, |inside, returned| condition_facts(inside, Some(returned))) {
                    Some(Conditions { facts, whole }) => Reading {
                        facts,
                        parts: Vec::new(),
                        whole,
                    },
                    None => of_facts(self.named_facts(target)),
                }
            }
            _ => of_facts(self.flag_fact(target).into_iter().collect()),
        }
    }
}

/// `conditionFacts`.
pub fn condition_facts<'s>(tables: &Tables<'_, '_, 's>, condition: Option<Node<'s>>) -> Conditions {
    let mut pending: Vec<Node> = condition.into_iter().collect();
    let mut found = Conditions {
        facts: Vec::new(),
        whole: true,
    };
    let mut next = 0;
    while let Some(node) = pending.get(next).copied() {
        next += 1;
        let read = tables.reading(node);
        found.whole &= read.whole;
        found.facts.extend(read.facts);
        for part in read.parts {
            if !pending.contains(&part) {
                pending.push(part);
            }
        }
    }
    found
}
