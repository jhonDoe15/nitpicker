//! Where the props of a component and the parameters of a function get their values: from every caller.
use super::names::Place;
use super::trace::{ANY, Followed, Item, Trace};
use super::uses::{Use, holder_of};
use super::values::{Value, list_given_to, prop_values, returned_by, value_of, variable_values};
use crate::typescript::typed::unused_api::syntax::{is_function_expression, literal_key_name, text, unwrap_expression};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use crate::typescript::types::tables::type_flags;

fn is_named_props(table: &NodeTable, node: u32) -> bool {
    table.kind(node) == K::PROPERTY_ACCESS_EXPRESSION
        && table.child(node, "name").is_some_and(|name| text(table, name) == "props")
}

fn class_around(table: &NodeTable, node: u32) -> Option<u32> {
    std::iter::successors(table.parent(node), |node| table.parent(*node))
        .find(|node| matches!(table.kind(*node), K::CLASS_DECLARATION | K::CLASS_EXPRESSION))
}

fn deeper(found: Vec<Item>, names: &[String]) -> Vec<Item> {
    found.into_iter().map(|item| item.deeper(names)).collect()
}

fn property_of_literal(object: &Place, names: &[String], table: &NodeTable) -> Option<Vec<Item>> {
    let (name, inner) = names.split_first()?;
    // An entry of a list may be this object itself.
    let mut found: Vec<Item> = (name == ANY && !inner.is_empty())
        .then(|| Item::Property(object.clone(), inner.to_vec()))
        .into_iter()
        .collect();
    for property in table.listed(object.node, "properties") {
        let key = table.child(property, "name");
        let value = match table.kind(property) {
            K::SPREAD_ASSIGNMENT => {
                let spread = object.at(table.child(property, "expression")?);
                found.push(Item::Property(spread, names.to_vec()));
                continue;
            }
            K::PROPERTY_ASSIGNMENT => table.child(property, "initializer")?,
            K::SHORTHAND_PROPERTY_ASSIGNMENT => key?,
            _ => continue,
        };
        let written = literal_key_name(table, key?);
        if name != ANY && written.as_ref() == Some(name) {
            found.clear();
        }
        if name == ANY || written.is_none_or(|written| written == *name) {
            found.push(Item::Value(object.at(value)).deeper(inner));
        }
    }
    Some(found)
}

impl Trace<'_, '_> {
    /// What `object` holds by these names, the first one its own.
    pub(super) fn property(&mut self, object: Place, names: &[String]) -> Followed<Vec<Item>> {
        let Some((name, inner)) = names.split_first() else { return Ok(Some(vec![Item::Value(object)])) };
        let table = self.analysis.table(&object.path)?;
        let node = unwrap_expression(&table, object.node);
        let same = |nodes: Vec<u32>| Some(nodes.into_iter().map(|node| Item::Value(object.at(node)).deeper(names)));
        let entries = |nodes: Vec<u32>| Some(nodes.into_iter().map(|node| Item::Value(object.at(node)).deeper(inner)));
        if is_named_props(&table, node) {
            return Ok(self.prop_of_props(&object.at(node), &table, name)?.map(|found| deeper(found, inner)));
        }
        if table.kind(node) == K::OBJECT_LITERAL_EXPRESSION {
            return Ok(property_of_literal(&object.at(node), names, &table));
        }
        if table.kind(node) == K::ARRAY_LITERAL_EXPRESSION && name == ANY {
            return Ok(entries(table.listed(node, "elements")).map(Iterator::collect));
        }
        match value_of(&table, node) {
            Value::Unknown => Ok(None),
            Value::Element(_) if name == ANY => Ok(Some(vec![Item::Value(object.at(node)).deeper(inner)])),
            Value::Element(tag) => match inner.split_first().filter(|_| name == "props") {
                Some((prop, inner)) => Ok(self.prop_of_tag(&object.at(tag), prop)?.map(|found| deeper(found, inner))),
                None => Ok(Some(Vec::new())),
            },
            Value::Nothing => Ok(Some(Vec::new())),
            Value::Same(nodes) => Ok(same(nodes).map(Iterator::collect)),
            Value::Listed(function) if name == ANY => {
                Ok(returned_by(&table, function).and_then(entries).map(Iterator::collect))
            }
            Value::Listed(function) | Value::Returned(function) => {
                Ok(returned_by(&table, function).and_then(same).map(Iterator::collect))
            }
            Value::Entry(list) => Ok(Some(vec![Item::Property(object.at(list), vec![ANY.to_string()]).deeper(names)])),
            Value::Member(outer, own) => Ok(Some(vec![Item::Property(object.at(outer), vec![own]).deeper(names)])),
            Value::Called(callee) => Ok(self.called(&object.at(callee))?.map(|found| deeper(found, names))),
            Value::Named(node) => self.property_of_name(&object.at(node), names),
        }
    }

    /// The prop `name` of `this.props` or `element.props`.
    fn prop_of_props(&mut self, props: &Place, table: &NodeTable, name: &str) -> Followed<Vec<Item>> {
        let Some(owner) = table.child(props.node, "expression") else { return Ok(None) };
        if table.kind(owner) != K::THIS_KEYWORD {
            return self.prop_of_elements(props.at(owner), name);
        }
        match class_around(table, props.node) {
            Some(class) => self.prop_of_component(&props.at(class), name),
            None => Ok(None),
        }
    }

    fn property_of_name(&mut self, name: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let Some(declaration) = self.declaration_of(name)? else { return Ok(None) };
        let table = self.analysis.table(&declaration.path)?;
        match table.kind(declaration.node) {
            K::PARAMETER => self.property_of_parameter(&declaration, names),
            K::BINDING_ELEMENT if table.child(declaration.node, "dotDotDotToken").is_some() => {
                let pattern = table.parent(declaration.node);
                let parameter = pattern.and_then(|pattern| table.parent(pattern));
                match parameter.filter(|parameter| table.kind(*parameter) == K::PARAMETER) {
                    Some(parameter) => self.property_of_parameter(&declaration.at(parameter), names),
                    None => Ok(None),
                }
            }
            K::BINDING_ELEMENT => Ok(self.element_of_pattern(&declaration)?.map(|found| deeper(found, names))),
            K::VARIABLE_DECLARATION => {
                let values = variable_values(&table, declaration.node).filter(|values| !values.is_empty());
                let items = |value| Item::Value(declaration.at(value)).deeper(names);
                Ok(values.map(|values| values.into_iter().map(items).collect()))
            }
            _ => Ok(None),
        }
    }

    /// The values of a prop of the elements that `owner` can be.
    pub(super) fn prop_of_elements(&mut self, owner: Place, name: &str) -> Followed<Vec<Item>> {
        let Some(tags) =
            Trace { analysis: self.analysis, names: self.names, seen: self.seen.clone() }.elements_of(owner)?
        else {
            return Ok(None);
        };
        let mut found = Vec::new();
        for tag in tags {
            let Some(values) = self.prop_of_tag(&tag, name)? else { return Ok(None) };
            found.extend(values);
        }
        Ok(Some(found))
    }

    pub(super) fn prop_of_tag(&mut self, tag: &Place, name: &str) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&tag.path)?;
        if name == ANY {
            return Ok(None);
        }
        let (values, spread) = prop_values(&table, tag.node, name);
        let mut found: Vec<Item> = values.into_iter().map(|value| Item::Value(tag.at(value))).collect();
        for object in spread {
            let place = tag.at(object);
            if self.may_hold(&place, name)? {
                found.push(Item::Property(place, vec![name.to_string()]));
            }
        }
        Ok(Some(found))
    }

    /// Whether an object may have the property, judged by its type.
    pub(super) fn may_hold(&mut self, object: &Place, name: &str) -> Result<bool, String> {
        let table = self.analysis.table(&object.path)?;
        let kind = self.analysis.session.type_at(&table.handle(object.node, &object.path))?;
        let Some(kind) = kind.filter(|kind| kind.flags & type_flags::ANY == 0) else {
            return Ok(true);
        };
        Ok(self.analysis.session.property_of(kind.id, name)?.is_some())
    }

    pub(super) fn prop_of_component(&mut self, holder: &Place, name: &str) -> Followed<Vec<Item>> {
        let Some(uses) = self.uses_of(holder.clone())? else { return Ok(None) };
        let mut found = Vec::new();
        for place in uses {
            let given = match place {
                Use::Tag(tag) => self.prop_of_tag(&tag, name)?,
                Use::Call(call) => {
                    let table = self.analysis.table(&call.path)?;
                    let first = table.listed(call.node, "arguments").first().copied();
                    first.map(|first| vec![Item::Property(call.at(first), vec![name.to_string()])])
                }
            };
            let Some(given) = given else { return Ok(None) };
            found.extend(given);
        }
        Ok(Some(found))
    }

    pub(super) fn property_of_parameter(&mut self, parameter: &Place, names: &[String]) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&parameter.path)?;
        let (Some(function), Some((name, inner))) = (table.parent(parameter.node), names.split_first()) else {
            return Ok(None);
        };
        let is_first = table.listed(function, "parameters").first() == Some(&parameter.node);
        match holder_of(&table, function).filter(|_| is_first && list_given_to(&table, function).is_none()) {
            Some(holder) => Ok(self.prop_of_component(&parameter.at(holder), name)?.map(|found| deeper(found, inner))),
            None => Ok(self.parameter(parameter)?.map(|found| deeper(found, names))),
        }
    }

    pub(super) fn parameter(&mut self, parameter: &Place) -> Followed<Vec<Item>> {
        let table = self.analysis.table(&parameter.path)?;
        let Some(function) = table.parent(parameter.node) else { return Ok(None) };
        let Some(index) = table.listed(function, "parameters").iter().position(|known| *known == parameter.node) else {
            return Ok(None);
        };
        if let Some(list) =
            list_given_to(&table, function).filter(|_| index == 0 && is_function_expression(&table, function))
        {
            return Ok(Some(vec![Item::Value(parameter.at(list))]));
        }
        let Some(holder) = holder_of(&table, function) else { return Ok(None) };
        let Some(uses) = self.uses_of(parameter.at(holder))? else { return Ok(None) };
        let mut found = Vec::new();
        for place in uses {
            let Use::Call(call) = place else { return Ok(None) };
            let table = self.analysis.table(&call.path)?;
            let arguments = table.listed(call.node, "arguments");
            if arguments.iter().any(|argument| table.kind(*argument) == K::SPREAD_ELEMENT) {
                return Ok(None);
            }
            found.extend(arguments.get(index).map(|argument| Item::Value(call.at(*argument))));
        }
        Ok(Some(found))
    }
}
