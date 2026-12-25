//! Maps whose entries NullAway cannot see are there, in two closed shapes: a private final map of enum keys that every
//! constructor fills with a `for (K key : K.values())` loop and nothing else changes, and a helper method whose one
//! statement puts the key into the map, called just before the read.
use super::super::Context;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::expr::{Binding, Call, Receiver};
use crate::java::types::model::{Field, Type, flag};
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const SAFE: [&str; 8] = [
    "get",
    "put",
    "putIfAbsent",
    "computeIfAbsent",
    "containsKey",
    "getOrDefault",
    "size",
    "isEmpty",
];
const FACTORIES: [&str; 6] = [
    "java.util.List",
    "java.util.Set",
    "java.util.Map",
    "java.util.Collections",
    "java.util.EnumSet",
    "java.util.Arrays",
];
const TYPES: [&str; 2] = ["class_declaration", "enum_declaration"];

fn nonnull(context: &Context, node: Node) -> bool {
    match node.kind() {
        "object_creation_expression" | "array_creation_expression" | "string_literal" | "lambda_expression" => true,
        "method_invocation" => {
            let owner = node
                .child_by_field_name("object")
                .and_then(|object| context.resolver.receiver(object));
            matches!(owner, Some(Receiver::Static(class)) if FACTORIES.contains(&class.as_str()))
        }
        _ => false,
    }
}

/// The map field a call or access names: `field` or `this.field`, written through no other object.
fn map_field<'a>(context: &'a Context, node: Node) -> Option<(String, &'a Field)> {
    let (name, written) = match node.kind() {
        "identifier" => (context.text(node), node),
        "field_access"
            if node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this") =>
        {
            let field = node.child_by_field_name("field")?;
            (context.text(field), field)
        }
        _ => return None,
    };
    match context.resolver.binding(written, name)? {
        Binding::Field(_, class, field) => Some((class.name.clone(), field)),
        Binding::Local(_) => None,
    }
}

fn declaration<'t>(context: &Context, root: Node<'t>, class: &str) -> Option<Node<'t>> {
    let mut found = None;
    walk(root, |node| {
        if found.is_none()
            && TYPES.contains(&node.kind())
            && context
                .resolver
                .scope
                .names
                .get(&node.id())
                .is_some_and(|name| name == class)
        {
            found = Some(node);
        }
    });
    found
}

/// Every use of the field in the file asks the map for an entry, puts one in, or tests for one.
fn only_filled(context: &Context, class: &str, field: &Field) -> bool {
    let mut safe = true;
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "identifier" || context.text(node) != field.name || !safe {
            return;
        }
        let Some(above) = parent(node) else { return };
        let unqualified = above.kind() == "field_access" && above.child_by_field_name("field") == Some(node);
        let used = if unqualified { above } else { node };
        let holder = parent(used);
        let declared = holder.is_some_and(|holder| {
            holder.kind() == "variable_declarator" && holder.child_by_field_name("name") == Some(node)
        });
        let assigned = holder.is_some_and(|holder| {
            holder.kind() == "assignment_expression" && holder.child_by_field_name("left") == Some(used)
        });
        let same = matches!(context.resolver.binding(node, &field.name), Some(Binding::Field(_, owner, _)) if owner.name == class);
        let read = holder.is_some_and(|holder| {
            holder.kind() == "method_invocation"
                && holder.child_by_field_name("object") == Some(used)
                && holder
                    .child_by_field_name("name")
                    .is_some_and(|name| SAFE.contains(&context.text(name)))
        });
        let puts = holder.filter(|_| read).is_some_and(|call| {
            let name = call.child_by_field_name("name").map(|name| context.text(name));
            let value = call
                .child_by_field_name("arguments")
                .map(named_children)
                .and_then(|given| given.get(1).copied());
            matches!(name, Some("put" | "putIfAbsent")) && value.is_none_or(|value| !nonnull(context, value))
        });
        if same && !declared && !assigned && (!read || puts) {
            safe = false;
        }
    });
    safe
}

/// A top-level statement of the constructor body: `for (K key : K.values()) field.put(key, <not null>);`.
fn fills(context: &Context, statement: Node, key: &str, field: &Field) -> bool {
    if statement.kind() != "enhanced_for_statement" {
        return false;
    }
    let values = statement
        .child_by_field_name("value")
        .filter(|value| value.kind() == "method_invocation");
    let all = values.is_some_and(|call| {
        let receiver = call
            .child_by_field_name("object")
            .and_then(|object| context.resolver.receiver(object));
        call.child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "values")
            && matches!(receiver, Some(Receiver::Static(owner)) if owner == key)
    });
    let body = statement.child_by_field_name("body");
    let steps: Vec<Node> = match body {
        Some(block) if block.kind() == "block" => named_children(block),
        Some(single) => vec![single],
        None => Vec::new(),
    };
    let variable = statement.child_by_field_name("name").map(|name| context.text(name));
    let put = steps
        .first()
        .filter(|_| steps.len() == 1)
        .and_then(|step| named_children(*step).into_iter().next())
        .filter(|call| call.kind() == "method_invocation");
    let puts = put.is_some_and(|call| {
        let arguments = call
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        let on_field = call
            .child_by_field_name("object")
            .and_then(|object| map_field(context, object))
            .is_some_and(|(_, own)| own.name == field.name);
        let named = call
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "put");
        let given = arguments
            .first()
            .is_some_and(|first| first.kind() == "identifier" && Some(context.text(*first)) == variable);
        on_field && named && given && arguments.get(1).is_some_and(|value| nonnull(context, *value))
    });
    all && puts
}

fn constructor_fills(context: &Context, constructor: Node, key: &str, field: &Field) -> bool {
    let Some(body) = constructor.child_by_field_name("body") else {
        return false;
    };
    let steps = named_children(body);
    if steps.first().is_some_and(|first| {
        first.kind() == "explicit_constructor_invocation" && context.text(*first).starts_with("this")
    }) {
        return true;
    }
    let at = steps.iter().position(|step| fills(context, *step, key, field));
    let returns = |step: &Node| {
        let mut found = false;
        walk(*step, |part| found |= part.kind() == "return_statement");
        found
    };
    at.is_some_and(|at| !steps[..at].iter().any(returns))
}

/// `field.get(key)` never gives null: the field is a private final map of enum keys that every constructor fills with
/// all the constants of the enum, nothing in the file takes an entry out, and the key is of the enum.
pub(super) fn filled_for_every_key(context: &Context, call: Node) -> bool {
    let (Some(object), Some(arguments)) = (
        call.child_by_field_name("object"),
        call.child_by_field_name("arguments"),
    ) else {
        return false;
    };
    let Some((class, field)) = map_field(context, object) else {
        return false;
    };
    if !field.is_private || field.flags & flag::FINAL == 0 || field.flags & flag::STATIC != 0 {
        return false;
    }
    let Type::Class(_, held) = &field.generic else {
        return false;
    };
    let Some(Type::Class(key, _)) = held.first() else {
        return false;
    };
    let index = context.resolver.index;
    if !index.get(key).is_some_and(|info| info.flags & flag::ENUM != 0) {
        return false;
    }
    let given = named_children(arguments);
    if given.len() != 1
        || context
            .resolver
            .type_of(given[0])
            .is_none_or(|kind| kind.name() != *key)
    {
        return false;
    }
    let root = context.file.tree.root_node();
    let Some(owner) = declaration(context, root, &class) else {
        return false;
    };
    let body = owner.child_by_field_name("body").map(children).unwrap_or_default();
    let constructors: Vec<Node> = body
        .into_iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .collect();
    !exposed_by_lombok(context, owner, field)
        && !constructors.is_empty()
        && constructors
            .iter()
            .all(|constructor| constructor_fills(context, *constructor, key, field))
        && only_filled(context, &class, field)
}

/// Lombok writes a getter or a setter for the field, which hands the map out.
fn exposed_by_lombok(context: &Context, class: Node, field: &Field) -> bool {
    let lombok = |holder: Node| {
        context
            .resolver
            .annotation_names(holder)
            .iter()
            .any(|name| name.starts_with("lombok."))
    };
    let members = class.child_by_field_name("body").map(children).unwrap_or_default();
    let declares = |member: &Node| {
        let declarators = crate::java::helpers::declarators(*member);
        member.kind() == "field_declaration"
            && declarators.iter().any(|part| {
                part.child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == field.name)
            })
    };
    lombok(class)
        || members
            .iter()
            .filter(|member| declares(member))
            .any(|member| lombok(*member))
}

/// The map a helper puts its argument into: the helper is a method of the file's class whose one statement is
/// `field.computeIfAbsent(key, ...)`, `field.put(key, <not null>)` or the same behind `if (!field.containsKey(key))`.
/// Gives the class that declares the field, and the field.
pub(super) fn helper_fills<'a>(context: &'a Context, call: Node, found: &Call) -> Option<(String, &'a Field)> {
    if found.method.parameters.len() != 1
        || call
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() != "this")
    {
        return None;
    }
    let own = enclosing_type(context.file, context.resolver.scope, call)?;
    let closed = found.method.is_private || found.method.is_static || found.method.flags & flag::FINAL != 0;
    if own != found.declaring || !closed {
        return None;
    }
    let owner = declaration(context, context.file.tree.root_node(), &own)?;
    let parameter_type = found.method.parameters.first().map(|kind| kind.name());
    let helper = owner
        .child_by_field_name("body")
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .find(|member| {
            let named = member
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == found.method.name);
            let list = member
                .child_by_field_name("parameters")
                .map(named_children)
                .unwrap_or_default();
            let typed = list
                .first()
                .and_then(|first| context.resolver.declared_type(*first, None))
                .map(|kind| kind.erased().name());
            member.kind() == "method_declaration" && named && list.len() == 1 && typed == parameter_type
        });
    let helper = helper?;
    let parameters = helper
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let parameter = parameters
        .first()
        .and_then(|parameter| parameter.child_by_field_name("name"))
        .map(|name| context.text(name))?;
    let steps = named_children(helper.child_by_field_name("body")?);
    if steps.len() != 1 || parameters.len() != 1 {
        return None;
    }
    let (statement, guarded) = match steps[0].kind() {
        "if_statement" if steps[0].child_by_field_name("alternative").is_none() => {
            (single(steps[0].child_by_field_name("consequence")?)?, true)
        }
        "expression_statement" => (steps[0], false),
        _ => return None,
    };
    let put = named_children(statement)
        .into_iter()
        .next()
        .filter(|put| put.kind() == "method_invocation")?;
    let arguments = put
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    let name = context.text(put.child_by_field_name("name")?);
    let key = arguments
        .first()
        .is_some_and(|first| first.kind() == "identifier" && context.text(*first) == parameter);
    let value_ok = match name {
        "computeIfAbsent" => !guarded,
        "put" | "putIfAbsent" => arguments.get(1).is_some_and(|value| nonnull(context, *value)),
        _ => false,
    };
    let (class, field) = map_field(context, put.child_by_field_name("object")?)?;
    (key && value_ok && (!guarded || tests_absence(context, steps[0], field, parameter))).then_some((class, field))
}

fn single(node: Node) -> Option<Node> {
    if node.kind() != "block" {
        return Some(node);
    }
    let inside = named_children(node);
    (inside.len() == 1).then(|| inside[0])
}

/// `!field.containsKey(key)` or `field.get(key) == null`.
fn tests_absence(context: &Context, statement: Node, field: &Field, key: &str) -> bool {
    let Some(test) = statement
        .child_by_field_name("condition")
        .and_then(|condition| named_children(condition).into_iter().next())
    else {
        return false;
    };
    let on_field = |call: Node, name: &str| {
        let object = call
            .child_by_field_name("object")
            .and_then(|object| map_field(context, object));
        let argument = call
            .child_by_field_name("arguments")
            .and_then(|list| named_children(list).into_iter().next());
        call.kind() == "method_invocation"
            && call
                .child_by_field_name("name")
                .is_some_and(|called| context.text(called) == name)
            && object.is_some_and(|(_, own)| own.name == field.name)
            && argument.is_some_and(|argument| context.text(argument) == key)
    };
    match test.kind() {
        "unary_expression" => test
            .child_by_field_name("operand")
            .is_some_and(|operand| on_field(operand, "containsKey")),
        "binary_expression" => {
            let (left, right) = (test.child_by_field_name("left"), test.child_by_field_name("right"));
            let equals = test
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "==");
            equals
                && left.is_some_and(|call| on_field(call, "get"))
                && right.is_some_and(|value| value.kind() == "null_literal")
        }
        _ => false,
    }
}
