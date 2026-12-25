//! What an expression is made of, as far as its own file tells.
use super::names::named_in;
use crate::typescript::typed::unused_api::syntax::{
    callee_name, is_function_expression, literal_key_name, text, unwrap_expression,
};
use crate::typescript::typed::unused_api::uses::{ASSIGNING, contains, function_around, is_function};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;

/// Methods that give back elements of the list they are called on.
pub const KEEPING: [&str; 9] = ["at", "concat", "filter", "find", "flat", "pop", "reverse", "slice", "toReversed"];
/// Methods that call the function they are given with each value of the list.
const EACH: [&str; 8] = ["every", "filter", "find", "findIndex", "flatMap", "forEach", "map", "some"];

/// What is known of an expression.
pub enum Value {
    /// It holds no element, or none that code outside can read.
    Nothing,
    /// An element, by its opening tag.
    Element(u32),
    /// It has the values of these expressions.
    Same(Vec<u32>),
    /// A name, whose declaration tells more.
    Named(u32),
    /// `object.name`.
    Member(u32, String),
    /// What a function gives back.
    Returned(u32),
    /// A list of what a function gives back.
    Listed(u32),
    /// An entry of this list or object.
    Entry(u32),
    /// The function that this expression stands for is called here.
    Called(u32),
    Unknown,
}

fn is_children_api(table: &NodeTable, callee: u32) -> bool {
    table.child(callee, "expression").and_then(|object| callee_name(table, object)).as_deref() == Some("Children")
}

fn called_value(table: &NodeTable, call: u32) -> Value {
    let arguments = table.listed(call, "arguments");
    let Some(callee) = table.child(call, "expression").map(|callee| unwrap_expression(table, callee)) else {
        return Value::Unknown;
    };
    let name = callee_name(table, callee).unwrap_or_default();
    let first = arguments.first().copied();
    let given = |index: usize| arguments.get(index).filter(|given| is_function_expression(table, **given)).copied();
    if name == "cloneElement" || (is_children_api(table, callee) && matches!(name.as_str(), "only" | "toArray")) {
        return first.map_or(Value::Unknown, |first| Value::Same(vec![first]));
    }
    if is_children_api(table, callee) && name == "map" {
        return given(1).map_or(Value::Unknown, Value::Listed);
    }
    if matches!(name.as_str(), "map" | "flatMap") {
        return given(0).map_or(Value::Unknown, Value::Listed);
    }
    if name == "useMemo" {
        return given(0).map_or(Value::Unknown, Value::Returned);
    }
    if name == "require" && first.is_some_and(|module| is_data_file(table, module)) {
        return Value::Nothing;
    }
    if table.kind(callee) == K::PROPERTY_ACCESS_EXPRESSION && KEEPING.contains(&name.as_str()) {
        let list = table.child(callee, "expression");
        if matches!(name.as_str(), "at" | "find" | "pop") {
            return list.map_or(Value::Unknown, Value::Entry);
        }
        let more = arguments.iter().copied().filter(|_| name == "concat");
        return Value::Same(list.into_iter().chain(more).collect());
    }
    Value::Called(callee)
}

fn is_data_file(table: &NodeTable, module: u32) -> bool {
    table.node_text(module).trim_end_matches(['\'', '"', '`']).ends_with(".json")
}

/// An object that is written out is no element itself, but the objects it spreads may be, and so may one that has the
/// props of an element.
fn literal_value(table: &NodeTable, object: u32) -> Value {
    let mut spread = Vec::new();
    for property in table.listed(object, "properties") {
        if table.kind(property) == K::SPREAD_ASSIGNMENT {
            spread.extend(table.child(property, "expression"));
        } else if table.child(property, "name").and_then(|name| literal_key_name(table, name)).as_deref()
            == Some("props")
        {
            return Value::Unknown;
        }
    }
    Value::Same(spread)
}

pub fn value_of(table: &NodeTable, node: u32) -> Value {
    let child = |name: &str| table.child(node, name);
    match table.kind(node) {
        K::JSX_ELEMENT => child("openingElement").map_or(Value::Unknown, Value::Element),
        K::JSX_SELF_CLOSING_ELEMENT => Value::Element(node),
        K::JSX_EXPRESSION | K::SPREAD_ELEMENT => {
            child("expression").map_or(Value::Nothing, |value| Value::Same(vec![value]))
        }
        K::JSX_FRAGMENT
        | K::JSX_TEXT
        | K::STRING_LITERAL
        | K::NUMERIC_LITERAL
        | K::NO_SUBSTITUTION_TEMPLATE_LITERAL
        | K::TEMPLATE_EXPRESSION
        | K::NULL_KEYWORD
        | K::TRUE_KEYWORD
        | K::FALSE_KEYWORD
        | K::PREFIX_UNARY_EXPRESSION
        | K::TYPE_OF_EXPRESSION
        | K::ARROW_FUNCTION
        | K::FUNCTION_EXPRESSION => Value::Nothing,
        K::CONDITIONAL_EXPRESSION => {
            Value::Same([child("whenTrue"), child("whenFalse")].into_iter().flatten().collect())
        }
        K::BINARY_EXPRESSION => binary_value(table, node),
        K::ARRAY_LITERAL_EXPRESSION => Value::Same(table.listed(node, "elements")),
        K::IDENTIFIER if text(table, node) == "undefined" => Value::Nothing,
        K::IDENTIFIER => Value::Named(node),
        K::PROPERTY_ACCESS_EXPRESSION => match (child("expression"), child("name")) {
            (Some(object), Some(name)) => Value::Member(object, text(table, name)),
            _ => Value::Unknown,
        },
        K::OBJECT_LITERAL_EXPRESSION => literal_value(table, node),
        K::ELEMENT_ACCESS_EXPRESSION => child("expression").map_or(Value::Unknown, Value::Entry),
        K::CALL_EXPRESSION => called_value(table, node),
        _ => Value::Unknown,
    }
}

fn binary_value(table: &NodeTable, node: u32) -> Value {
    let operator = table.child(node, "operatorToken").map(|operator| table.kind(operator));
    let (left, right) = (table.child(node, "left"), table.child(node, "right"));
    match operator {
        Some(K::AMPERSAND_AMPERSAND_TOKEN | K::COMMA_TOKEN) => Value::Same(right.into_iter().collect()),
        Some(K::BAR_BAR_TOKEN | K::QUESTION_QUESTION_TOKEN) => Value::Same(left.into_iter().chain(right).collect()),
        Some(kind) if ASSIGNING.contains(&kind) => Value::Same(right.into_iter().collect()),
        _ => Value::Nothing,
    }
}

/// The values that a function gives back; none when it has no body.
pub fn returned_by(table: &NodeTable, function: u32) -> Option<Vec<u32>> {
    let body = table.child(function, "body")?;
    if table.kind(body) != K::BLOCK {
        return Some(vec![body]);
    }
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if table.kind(node) == K::RETURN_STATEMENT {
            found.extend(table.child(node, "expression"));
        } else if !is_function(table.kind(node)) && table.kind(node) != K::CLASS_EXPRESSION {
            pending.extend(table.children(node));
        }
    }
    Some(found)
}

/// The list whose values a function written into a call (`list.map((value) => ...)`) gets one by one.
pub fn list_given_to(table: &NodeTable, function: u32) -> Option<u32> {
    let call = table.parent(function).filter(|parent| table.kind(*parent) == K::CALL_EXPRESSION)?;
    let callee =
        table.child(call, "expression").filter(|callee| table.kind(*callee) == K::PROPERTY_ACCESS_EXPRESSION)?;
    let is_each = callee_name(table, callee).is_some_and(|name| EACH.contains(&name.as_str()));
    let arguments = table.listed(call, "arguments");
    if !is_each {
        None
    } else if is_children_api(table, callee) {
        (arguments.get(1) == Some(&function)).then(|| arguments[0])
    } else {
        (arguments.first() == Some(&function)).then(|| table.child(callee, "expression")).flatten()
    }
}

fn is_assigned(table: &NodeTable, outer: u32, node: u32) -> bool {
    table.kind(outer) == K::BINARY_EXPRESSION
        && table.child(outer, "left") == Some(node)
        && table.child(outer, "operatorToken").is_some_and(|operator| ASSIGNING.contains(&table.kind(operator)))
}

/// Whether `Object.assign(object, ...)` fills the object at `node`.
fn is_filled(table: &NodeTable, call: u32, node: u32) -> bool {
    let name = table.child(call, "expression").and_then(|callee| callee_name(table, callee));
    name.as_deref() == Some("assign") && table.listed(call, "arguments").first() == Some(&node)
}

/// The values that `list.push(...)` or `list[0] = ...` adds, where `access` is the member of the list; none when it
/// changes a member by its name or something further inside.
fn changed_at(table: &NodeTable, access: u32) -> Option<Vec<u32>> {
    let is_access =
        |node: &u32| matches!(table.kind(*node), K::PROPERTY_ACCESS_EXPRESSION | K::ELEMENT_ACCESS_EXPRESSION);
    let mut last = access;
    while let Some(outer) =
        table.parent(last).filter(is_access).filter(|outer| table.child(*outer, "expression") == Some(last))
    {
        last = outer;
    }
    let Some(outer) = table.parent(last) else { return Some(Vec::new()) };
    let is_adding = table.kind(outer) == K::CALL_EXPRESSION
        && table.child(outer, "expression") == Some(last)
        && callee_name(table, last).is_some_and(|name| matches!(name.as_str(), "push" | "unshift" | "splice" | "fill"));
    if is_adding {
        return (last == access).then(|| table.listed(outer, "arguments"));
    }
    if !is_assigned(table, outer, last) {
        return Some(Vec::new());
    }
    let is_entry = last == access && table.kind(access) == K::ELEMENT_ACCESS_EXPRESSION;
    is_entry.then(|| table.child(outer, "right").into_iter().collect())
}

/// The values that a variable gets after its declaration, also as entries of its list; none when other code that it is
/// given to may fill it.
fn given_later(table: &NodeTable, name: u32) -> Option<Vec<u32>> {
    let mut found = Vec::new();
    let scope = function_around(table, name);
    for node in named_in(table, &text(table, name)).filter(|node| contains(table, scope, *node)) {
        let Some(parent) = table.parent(node) else { continue };
        let holds = |property: &str| table.child(parent, property) == Some(node);
        match table.kind(parent) {
            K::BINARY_EXPRESSION if holds("left") => found.extend(table.child(parent, "right")),
            K::PROPERTY_ACCESS_EXPRESSION | K::ELEMENT_ACCESS_EXPRESSION if holds("expression") => {
                found.extend(changed_at(table, parent)?);
            }
            K::CALL_EXPRESSION if is_filled(table, parent, node) => return None,
            K::VARIABLE_DECLARATION if is_list(table, name) => return None,
            K::CALL_EXPRESSION if !holds("expression") && is_list(table, name) => return None,
            _ => {}
        }
    }
    Some(found)
}

/// Whether a variable starts as a list that is written out, which other code can add to.
fn is_list(table: &NodeTable, name: u32) -> bool {
    let first = table.parent(name).and_then(|declaration| table.child(declaration, "initializer"));
    first.is_some_and(|first| table.kind(unwrap_expression(table, first)) == K::ARRAY_LITERAL_EXPRESSION)
}

/// The values of the prop `name` that a tag gives, and the objects it spreads that may hold it.
pub fn prop_values(table: &NodeTable, tag: u32, name: &str) -> (Vec<u32>, Vec<u32>) {
    let element = table.parent(tag).filter(|_| table.kind(tag) == K::JSX_OPENING_ELEMENT);
    let written = element.map(|element| table.listed(element, "children")).unwrap_or_default();
    // Bit 24 of a JSX text is "only white space".
    let is_shown = |child: &u32| table.kind(*child) != K::JSX_TEXT || !table.data_bit(*child, 24);
    if name == "children" && written.iter().any(is_shown) {
        return (written, Vec::new());
    }
    let (mut values, mut spread) = (Vec::new(), Vec::new());
    let attributes = table.child(tag, "attributes").map(|attributes| table.listed(attributes, "properties"));
    for attribute in attributes.unwrap_or_default() {
        if table.kind(attribute) == K::JSX_SPREAD_ATTRIBUTE {
            spread.extend(table.child(attribute, "expression"));
        } else if table.child(attribute, "name").is_some_and(|found| table.node_text(found) == name) {
            spread.clear();
            values = table.child(attribute, "initializer").into_iter().collect();
        }
    }
    (values, spread)
}

/// Every value that a variable gets; none when other code may give it one.
pub fn variable_values(table: &NodeTable, declaration: u32) -> Option<Vec<u32>> {
    let statement = table.parent(declaration).and_then(|list| table.parent(list));
    let looped = statement.filter(|statement| table.kind(*statement) == K::FOR_OF_STATEMENT);
    if let Some(looped) = looped {
        return table.child(looped, "expression").map(|list| vec![list]);
    }
    let first = table.child(declaration, "initializer");
    let name = table.child(declaration, "name").filter(|name| table.kind(*name) == K::IDENTIFIER);
    let later = match name {
        Some(name) => given_later(table, name)?,
        None => Vec::new(),
    };
    Some(first.into_iter().chain(later).collect())
}
