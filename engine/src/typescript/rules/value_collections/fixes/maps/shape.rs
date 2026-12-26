//! `lookupShape` (`lookup-shape.mts`): `list.find((item) => item.key === value)` and its kin, with a plain list name
//! and a value that is simple to read again.
use super::super::is_simple_value;
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::repeated_work::reads_name;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::{equality_sides, returned_expression};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Some,
    Find,
    FindLast,
    FindIndex,
    FindLastIndex,
}

impl Method {
    fn named(name: &str) -> Option<Method> {
        match name {
            "some" => Some(Method::Some),
            "find" => Some(Method::Find),
            "findLast" => Some(Method::FindLast),
            "findIndex" => Some(Method::FindIndex),
            "findLastIndex" => Some(Method::FindLastIndex),
            _ => None,
        }
    }

    pub fn is_index(self) -> bool {
        matches!(self, Method::FindIndex | Method::FindLastIndex)
    }

    /// The first match counts, so a later item with the same key must not replace it.
    pub fn keeps_first(self) -> bool {
        matches!(self, Method::Find | Method::FindIndex)
    }
}

pub struct LookupShape<'v> {
    pub method: Method,
    pub receiver: Node<'v>,
    pub list: String,
    pub parameter: String,
    pub key: String,
    pub key_node: Node<'v>,
    pub value: Node<'v>,
}

fn key_of(side: Node, parameter: &str) -> Option<String> {
    let member = unwrapped(side);
    let plain = member.is("MemberExpression") && !member.flag("optional") && !member.flag("computed");
    let object = plain.then(|| member.node("object")).flatten()?;
    (object.is("Identifier") && object.name().as_deref() == Some(parameter))
        .then(|| member_name(member))
        .flatten()
}

fn callback_parameter(callback: Node) -> Option<String> {
    if !callback.is("ArrowFunctionExpression") || callback.flag("async") {
        return None;
    }
    let params = callback.list("params");
    let [Some(only)] = params.as_slice() else { return None };
    only.is("Identifier").then(|| name_of(Some(*only))).flatten()
}

pub fn lookup_shape(call: Node) -> Option<LookupShape> {
    let member = called_member(call).filter(|member| !member.flag("optional") && !call.flag("optional"))?;
    let method = Method::named(&member_name(member)?)?;
    let receiver = member.node("object").filter(|object| object.is("Identifier"))?;
    let arguments = call.list("arguments");
    let [Some(callback)] = arguments.as_slice() else {
        return None;
    };
    let parameter = callback_parameter(*callback)?;
    let (left, right) = equality_sides(returned_expression(Some(*callback)))?;
    let list = name_of(Some(receiver)).filter(|name| *name != parameter)?;
    let (key, key_node, value) = [(left, right), (right, left)].into_iter().find_map(|(side, value)| {
        let key = key_of(side, &parameter)?;
        (is_simple_value(value) && !reads_name(value, &parameter)).then_some((key, side, value))
    })?;
    Some(LookupShape {
        method,
        receiver,
        list,
        parameter,
        key,
        key_node,
        value,
    })
}
