//! `sortedExtreme`: a sort whose first or last element is all that is taken.
use super::runs::{method_call_on, number_value};
use super::scans::later_reads::is_read_after_sort;
use crate::typescript::rules::repeated_runs::{called_member, member_name, outer_of, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

fn is_index_zero(property: Node) -> bool {
    let value = unwrapped(property);
    number_value(Some(value)) == Some(0.0)
        || (value.is("Literal")
            && matches!(value.get("value"), Value::Text(..))
            && value.text("value").as_deref() == Some("0"))
}

fn is_first_element_read(member: Node) -> bool {
    let outer = outer_of(member);
    let parent = outer.parent();
    let written = parent.is_some_and(|parent| {
        (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
            || (parent.is("UpdateExpression") && parent.node("argument") == Some(outer))
            || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("delete"))
    });
    member.flag("computed") && !written && member.node("property").is_some_and(is_index_zero)
}

fn takes_end(call: Node) -> bool {
    let outer = outer_of(call);
    if let Some(declarator) = outer
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(outer))
    {
        let Some(id) = declarator.node("id").filter(|id| id.is("ArrayPattern")) else {
            return false;
        };
        let elements = id.list("elements");
        return elements.len() == 1 && !elements[0].is_some_and(|element| element.is("RestElement"));
    }
    let Some(method) = method_call_on(call) else {
        return false;
    };
    if let Some(member) = method.member {
        return is_first_element_read(member);
    }
    let Some(called) = method.call else { return false };
    let arguments = called.list("arguments");
    let name = method.name.as_deref();
    if matches!(name, Some("pop" | "shift")) {
        return arguments.is_empty();
    }
    if name.is_none() && called_member(called).is_some_and(is_first_element_read) {
        return true;
    }
    let position = number_value(arguments.first().copied().flatten());
    name == Some("at") && arguments.len() == 1 && matches!(position, Some(value) if value == 0.0 || value == -1.0)
}

fn sorts_shared_array<'v>(scopes: &Scopes<'_, 'v>, member: Node<'v>, call: Node<'v>) -> bool {
    if member_name(member).as_deref() != Some("sort") {
        return false;
    }
    let Some(receiver) = member.node("object").map(unwrapped) else {
        return false;
    };
    if receiver.is("Identifier") {
        return is_read_after_sort(scopes, receiver, call);
    }
    receiver.is("MemberExpression") || receiver.is("ThisExpression")
}

/// The method that sorts, when a call sorts only to take one end.
pub fn sorted_extreme<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> Option<String> {
    let member = called_member(call)?;
    let method = member_name(member).filter(|method| method == "sort" || method == "toSorted")?;
    if !takes_end(call) || sorts_shared_array(scopes, member, call) {
        return None;
    }
    Some(method)
}
