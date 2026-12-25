//! What an expression is made of, as far as its own file tells.
use crate::typescript::typed::unused_api::syntax::{callee_name, is_function_expression, text, unwrap_expression};
use crate::typescript::typed::unused_api::uses::{ASSIGNING, is_function};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;

/// Methods that give back elements of the list they are called on.
pub const KEEPING: [&str; 12] = [
    "at",
    "concat",
    "filter",
    "find",
    "flat",
    "pop",
    "reverse",
    "shift",
    "slice",
    "sort",
    "toReversed",
    "toSorted",
];
/// Those among them that give back one entry.
pub const SINGLE: [&str; 4] = ["at", "find", "pop", "shift"];
/// The function of React that gives an element more props.
pub const CLONING: &str = "cloneElement";
/// Methods that call the function they are given with each value of the list.
const EACH: [&str; 8] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "flatMap",
    "forEach",
    "map",
    "some",
];

/// What is known of an expression.
pub enum Value {
    /// It holds no element, or none that code outside can read.
    Nothing,
    /// An element, by its opening tag.
    Element(u32),
    /// `<>...</>`, by its children.
    Fragment(Vec<u32>),
    /// The element at `element`, with more props and other children.
    Cloned {
        element: u32,
        props: Option<u32>,
        children: Vec<u32>,
    },
    /// An object that is written out.
    Literal,
    /// A list that is written out, by its entries.
    List(Vec<u32>),
    /// It has the values of these expressions.
    Same(Vec<u32>),
    /// The entries of this list.
    Spread(u32),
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
    table
        .child(callee, "expression")
        .and_then(|object| callee_name(table, object))
        .as_deref()
        == Some("Children")
}

/// What a call of `cloneElement`, by any name, gives back.
pub fn cloned_value(table: &NodeTable, call: u32) -> Value {
    let arguments = table.listed(call, "arguments");
    let is_plain = arguments
        .iter()
        .all(|argument| table.kind(*argument) != K::SPREAD_ELEMENT);
    match arguments.first().filter(|_| is_plain) {
        None => Value::Unknown,
        Some(element) => Value::Cloned {
            element: *element,
            props: arguments.get(1).copied(),
            children: arguments.get(2..).unwrap_or_default().to_vec(),
        },
    }
}

fn called_value(table: &NodeTable, call: u32) -> Value {
    let arguments = table.listed(call, "arguments");
    let Some(callee) = table
        .child(call, "expression")
        .map(|callee| unwrap_expression(table, callee))
    else {
        return Value::Unknown;
    };
    let name = callee_name(table, callee).unwrap_or_default();
    let first = arguments.first().copied();
    let given = |index: usize| {
        arguments
            .get(index)
            .filter(|given| is_function_expression(table, **given))
            .copied()
    };
    if name == CLONING {
        return cloned_value(table, call);
    }
    if is_children_api(table, callee) && matches!(name.as_str(), "only" | "toArray") {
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
        if SINGLE.contains(&name.as_str()) {
            return list.map_or(Value::Unknown, Value::Entry);
        }
        let more = arguments.iter().copied().filter(|_| name == "concat");
        return Value::Same(list.into_iter().chain(more).collect());
    }
    Value::Called(callee)
}

fn is_data_file(table: &NodeTable, module: u32) -> bool {
    table
        .node_text(module)
        .trim_end_matches(['\'', '"', '`'])
        .ends_with(".json")
}

pub fn value_of(table: &NodeTable, node: u32) -> Value {
    let child = |name: &str| table.child(node, name);
    match table.kind(node) {
        K::JSX_ELEMENT => child("openingElement").map_or(Value::Unknown, Value::Element),
        K::JSX_SELF_CLOSING_ELEMENT => Value::Element(node),
        K::JSX_EXPRESSION => child("expression").map_or(Value::Nothing, |value| Value::Same(vec![value])),
        K::SPREAD_ELEMENT => child("expression").map_or(Value::Unknown, Value::Spread),
        K::JSX_FRAGMENT => Value::Fragment(table.listed(node, "children")),
        K::JSX_TEXT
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
        K::ARRAY_LITERAL_EXPRESSION => Value::List(table.listed(node, "elements")),
        K::IDENTIFIER if text(table, node) == "undefined" => Value::Nothing,
        K::IDENTIFIER => Value::Named(node),
        K::PROPERTY_ACCESS_EXPRESSION => match (child("expression"), child("name")) {
            (Some(object), Some(name)) => Value::Member(object, text(table, name)),
            _ => Value::Unknown,
        },
        K::OBJECT_LITERAL_EXPRESSION => Value::Literal,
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
    let call = table
        .parent(function)
        .filter(|parent| table.kind(*parent) == K::CALL_EXPRESSION)?;
    let callee = table
        .child(call, "expression")
        .filter(|callee| table.kind(*callee) == K::PROPERTY_ACCESS_EXPRESSION)?;
    let is_each = callee_name(table, callee).is_some_and(|name| EACH.contains(&name.as_str()));
    let arguments = table.listed(call, "arguments");
    if !is_each {
        None
    } else if is_children_api(table, callee) {
        (arguments.get(1) == Some(&function)).then(|| arguments[0])
    } else {
        (arguments.first() == Some(&function))
            .then(|| table.child(callee, "expression"))
            .flatten()
    }
}

/// The values of the prop `name` that a tag gives, or of all its props, and the objects it spreads that may hold them.
pub fn prop_values(table: &NodeTable, tag: u32, name: Option<&str>) -> (Vec<u32>, Vec<u32>) {
    let element = table.parent(tag).filter(|_| table.kind(tag) == K::JSX_OPENING_ELEMENT);
    let mut written = element
        .map(|element| table.listed(element, "children"))
        .unwrap_or_default();
    // Bit 24 of a JSX text is "only white space".
    let is_shown = |child: &u32| table.kind(*child) != K::JSX_TEXT || !table.data_bit(*child, 24);
    if name.is_some_and(|name| name != "children") || !written.iter().any(is_shown) {
        written.clear();
    } else if name.is_some() {
        return (written, Vec::new());
    }
    let (mut values, mut spread) = (written, Vec::new());
    let attributes = table
        .child(tag, "attributes")
        .map(|attributes| table.listed(attributes, "properties"));
    for attribute in attributes.unwrap_or_default() {
        if table.kind(attribute) == K::JSX_SPREAD_ATTRIBUTE {
            spread.extend(table.child(attribute, "expression"));
            continue;
        }
        let is_named = |name: &str| {
            table
                .child(attribute, "name")
                .is_some_and(|own| table.node_text(own) == name)
        };
        match name {
            None => values.extend(table.child(attribute, "initializer")),
            Some(name) if is_named(name) => {
                spread.clear();
                values = table.child(attribute, "initializer").into_iter().collect();
            }
            Some(_) => {}
        }
    }
    (values, spread)
}
