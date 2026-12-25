//! Where the props of a component and the parameters of a function get their values: from every caller.
use super::names::{Place, Use, holder_of};
use super::trace::{ANY, BELOW, Followed, Item, PROPS, Trace, before};
use super::values::{list_given_to, prop_values, returned_by};
use crate::typescript::typed::unused_api::syntax::{is_function_expression, literal_key_name, text};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use crate::typescript::types::tables::type_flags;

fn class_around(table: &NodeTable, node: u32) -> Option<u32> {
    std::iter::successors(table.parent(node), |node| table.parent(*node))
        .find(|node| matches!(table.kind(*node), K::CLASS_DECLARATION | K::CLASS_EXPRESSION))
}

/// The value of `static defaultProps` in a class.
fn default_props(table: &NodeTable, class: u32) -> Option<u32> {
    let is_default = |member: &u32| {
        table.has_modifier(*member, K::STATIC_KEYWORD)
            && table
                .child(*member, "name")
                .is_some_and(|name| text(table, name) == "defaultProps")
    };
    table
        .listed(class, "members")
        .into_iter()
        .find(is_default)
        .and_then(|member| table.child(member, "initializer"))
}

impl Trace<'_, '_> {
    /// What an object that is written out holds by these names.
    pub(super) fn of_literal(&self, object: &Place, table: &NodeTable, names: &[String]) -> Option<Vec<Item>> {
        let first = names.first().map(String::as_str);
        let inner = if first == Some(BELOW) {
            names
        } else {
            names.get(1..).unwrap_or_default()
        };
        let is_every = matches!(first, Some(ANY | BELOW));
        // An entry of a list may be this object itself.
        let is_entry = first == Some(ANY) && !inner.is_empty();
        let mut found: Vec<Item> = is_entry.then(|| Item::new(object.clone(), inner)).into_iter().collect();
        for property in table.listed(object.node, "properties") {
            if table.kind(property) == K::SPREAD_ASSIGNMENT {
                found.push(Item::new(object.at(table.child(property, "expression")?), names));
                continue;
            }
            let name = table.child(property, "name")?;
            let key = literal_key_name(table, name);
            let Some(first) = first else {
                // One that has the props of an element may stand for it.
                if key.as_deref().is_none_or(|key| key == PROPS) {
                    return None;
                }
                continue;
            };
            if !is_every && key.as_deref().is_some_and(|key| key != first) {
                continue;
            }
            if !is_every && key.is_some() {
                found.clear();
            }
            let values = match table.kind(property) {
                K::PROPERTY_ASSIGNMENT => vec![table.child(property, "initializer")?],
                K::SHORTHAND_PROPERTY_ASSIGNMENT => vec![name],
                K::GET_ACCESSOR => returned_by(table, property)?,
                K::SET_ACCESSOR => return None,
                _ => Vec::new(),
            };
            found.extend(values.into_iter().map(|value| Item::new(object.at(value), inner)));
        }
        Some(found)
    }

    /// What a tag gives by the prop `names[0]` and the names inside it.
    pub(super) fn prop_of_tag(&mut self, tag: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let Some((name, inner)) = names.split_first().filter(|(name, _)| *name != ANY) else {
            return Ok(None);
        };
        let table = self.analysis.table(&tag.path)?;
        let (values, spread) = prop_values(&table, tag.node, Some(name.as_str()).filter(|name| *name != BELOW));
        let inner = if name == BELOW { names } else { inner };
        let mut found: Vec<Item> = values
            .into_iter()
            .map(|value| Item::new(tag.at(value), inner))
            .collect();
        for object in spread {
            let place = tag.at(object);
            let is_unlikely = name != BELOW && !self.may_have(&place, name)?;
            found.push(Item {
                is_unlikely,
                ..Item::new(place, names)
            });
        }
        Ok(Some(found))
    }

    /// Whether an object may have the property, judged by its type.
    pub(super) fn may_have(&mut self, object: &Place, name: &str) -> Result<bool, String> {
        let table = self.analysis.table(&object.path)?;
        let kind = self
            .analysis
            .session
            .type_at(&table.handle(object.node, &object.path))?;
        let open = type_flags::ANY | type_flags::UNKNOWN | type_flags::INSTANTIABLE;
        let Some(kind) = kind.filter(|kind| kind.flags & open == 0) else {
            return Ok(true);
        };
        Ok(self.analysis.session.property_of(kind.id, name)?.is_some())
    }

    /// What `this.props` holds in a class.
    pub(super) fn of_own_props(&mut self, props: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&props.path)?;
        let Some(class) = class_around(&table, props.node).map(|class| props.at(class)) else {
            return Ok(None);
        };
        let given = default_props(&table, class.node).map(|given| Item::new(class.at(given), names));
        Ok(self
            .given_at(&class, 0, names)?
            .map(|found| found.into_iter().chain(given).collect()))
    }

    /// What every use of the function or class gives as its parameter `index`, which for a tag are the props.
    fn given_at(&mut self, holder: &Place, index: usize, names: &[String]) -> Followed<Vec<Item>> {
        let Some(uses) = self.uses_of(holder)? else {
            return Ok(None);
        };
        let mut found = if index == 0 {
            self.cloned(&uses, names)?
        } else {
            Vec::new()
        };
        for place in uses.iter() {
            match place {
                Use::Tag(_) if index > 0 => {}
                Use::Tag(tag) if names.is_empty() => {
                    // `<Part {...element} />` makes the props an element.
                    let table = self.analysis.table(&tag.path)?;
                    for object in prop_values(&table, tag.node, Some(PROPS)).1 {
                        let place = tag.at(object);
                        let is_unlikely = !self.may_have(&place, PROPS)?;
                        found.push(Item {
                            is_unlikely,
                            ..Item::new(place, &[])
                        });
                    }
                }
                Use::Tag(tag) => {
                    let Some(given) = self.prop_of_tag(tag, names)? else {
                        return Ok(None);
                    };
                    found.extend(given);
                }
                Use::Call(call) => {
                    let table = self.analysis.table(&call.path)?;
                    let arguments = table.listed(call.node, "arguments");
                    let is_plain = |argument: &u32| table.kind(*argument) != K::SPREAD_ELEMENT;
                    if !arguments.iter().take(index + 1).all(is_plain) {
                        return Ok(None);
                    }
                    found.extend(
                        arguments
                            .get(index)
                            .map(|argument| Item::new(call.at(*argument), names)),
                    );
                }
            }
        }
        Ok(Some(found))
    }

    pub(super) fn of_parameter(&mut self, parameter: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&parameter.path)?;
        let Some(function) = table.parent(parameter.node) else {
            return Ok(None);
        };
        let position = table
            .listed(function, "parameters")
            .iter()
            .position(|known| *known == parameter.node);
        let Some(index) = position.filter(|_| table.child(parameter.node, "dotDotDotToken").is_none()) else {
            return Ok(None);
        };
        let first = table
            .child(parameter.node, "initializer")
            .map(|value| Item::new(parameter.at(value), names));
        let list = list_given_to(&table, function).filter(|_| index == 0 && is_function_expression(&table, function));
        let given = match (list, holder_of(&table, function)) {
            (Some(list), _) => Some(vec![Item::new(parameter.at(list), &before(ANY, names))]),
            (None, Some(holder)) => self.given_at(&parameter.at(holder), index, names)?,
            (None, None) => None,
        };
        Ok(given.map(|given| given.into_iter().chain(first).collect()))
    }

    /// What the object or list holds that a pattern takes apart.
    pub(super) fn taken_apart(&mut self, pattern: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&pattern.path)?;
        let Some(holder) = table.parent(pattern.node).map(|holder| pattern.at(holder)) else {
            return Ok(None);
        };
        match table.kind(holder.node) {
            K::VARIABLE_DECLARATION => self.of_variable(&holder, names),
            K::PARAMETER => self.of_parameter(&holder, names),
            K::BINDING_ELEMENT => self.of_binding(&holder, names),
            _ => Ok(None),
        }
    }

    pub(super) fn of_binding(&mut self, element: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&element.path)?;
        let child = |name: &str| table.child(element.node, name);
        let Some(pattern) = table.parent(element.node) else {
            return Ok(None);
        };
        let first = child("initializer").map(|value| Item::new(element.at(value), names));
        let is_rest = child("dotDotDotToken").is_some();
        let names = if is_rest {
            names.to_vec()
        } else if table.kind(pattern) == K::ARRAY_BINDING_PATTERN {
            before(ANY, names)
        } else {
            let key = child("propertyName")
                .or_else(|| child("name"))
                .and_then(|name| literal_key_name(&table, name));
            before(key.as_deref().unwrap_or(ANY), names)
        };
        let found = self.taken_apart(&element.at(pattern), &names)?;
        Ok(found.map(|found| found.into_iter().chain(first).collect()))
    }
}
