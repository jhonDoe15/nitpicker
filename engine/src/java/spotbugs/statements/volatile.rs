//! VO_VOLATILE_INCREMENT: `field++` and the forms javac compiles to the same read, add one, write: `field--`,
//! `field += 1`, `field -= 1`, `field = field + 1`. Only an instance field of type `int` or `long` counts, and only
//! when the new value is not used; `field += 2`, `field = 1 + field` and static fields are silent.
//!
//! VO_VOLATILE_REFERENCE_TO_ARRAY: a volatile field that holds an array, when the field is written and every write in
//! the file is in a field initializer, a constructor or an initializer block. A field that is never written, or that a
//! method or lambda writes too, is silent.
use super::super::observed::field_key;
use super::super::{Context, names};
use crate::engine::source::Up;
use crate::engine::source::{children, parent, walk};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

/// Whether code runs while the object or class is being set up: a field initializer, a constructor, an initializer
/// block. A method, and a lambda inside any of them, is not.
fn in_setup(node: Node) -> bool {
    let mut current = node;
    while let Some(holder) = current.up() {
        match holder.kind() {
            "lambda_expression" | "method_declaration" | "class_body" => return false,
            "constructor_declaration"
            | "compact_constructor_declaration"
            | "static_initializer"
            | "field_declaration" => return true,
            "block" if holder.up().is_some_and(|outer| outer.kind() == "class_body") => return true,
            _ => current = holder,
        }
    }
    false
}

/// Reports each volatile array field of the class that is only written during setup.
pub fn arrays(context: &Context, class: Node) {
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let Some(body) = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
    else {
        return;
    };
    let mut fields = Vec::new();
    for member in children(body)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration")
    {
        let volatile = children(member)
            .into_iter()
            .filter(|part| part.kind() == "modifiers")
            .flat_map(children)
            .any(|part| context.text(part) == "volatile");
        let array_type = member
            .child_by_field_name("type")
            .is_some_and(|kind| kind.kind() == "array_type");
        if !volatile {
            continue;
        }
        for declarator in children(member)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
        {
            let dimensions = declarator.child_by_field_name("dimensions").is_some();
            if let Some(name) = declarator
                .child_by_field_name("name")
                .filter(|_| array_type || dimensions)
            {
                fields.push((declarator, context.text(name).to_string()));
            }
        }
    }
    if fields.is_empty() {
        return;
    }
    // Per field: whether it is written, and whether every write is during setup.
    let mut writes: std::collections::HashMap<String, (bool, bool)> = std::collections::HashMap::new();
    walk(context.file.tree.root_node(), |node| {
        let name = match node.kind() {
            "variable_declarator"
                if node.child_by_field_name("value").is_some()
                    && node.up().is_some_and(|holder| holder.kind() == "field_declaration") =>
            {
                let ours = node
                    .up()
                    .and_then(|field| field.up())
                    .is_some_and(|holder| holder.id() == body.id());
                node.child_by_field_name("name")
                    .filter(|_| ours)
                    .map(|name| context.text(name).to_string())
            }
            "assignment_expression" => {
                let key = node
                    .child_by_field_name("left")
                    .and_then(|left| field_key(context, left));
                key.filter(|key| key.0 == own).map(|key| key.1)
            }
            _ => None,
        };
        if let Some(name) = name {
            let entry = writes.entry(name).or_insert((true, false));
            entry.0 &= in_setup(node);
            entry.1 = true;
        }
    });
    for (declarator, name) in fields {
        if writes.get(&name).is_none_or(|(setup, written)| !*written || !*setup) {
            continue;
        }
        let shown = format!("{}.{name}", names::binary(context, &own));
        let message = format!("{shown} is a volatile reference to an array; the array elements are non-volatile");
        let place = super::super::place::member(context, &own, &name);
        context.report_listed(
            "VO_VOLATILE_REFERENCE_TO_ARRAY",
            declarator,
            0,
            message,
            place,
            2,
            vec![shown],
        );
    }
}

/// The field written by an increment-shaped expression: its declaring class and name.
fn incremented(context: &Context, node: Node) -> Option<(String, String)> {
    match node.kind() {
        "update_expression" => field_key(context, unwrap(node.named_child(0)?)),
        "assignment_expression" => {
            let left = node.child_by_field_name("left")?;
            let right = unwrap(node.child_by_field_name("right")?);
            let operator = context.text(node.child_by_field_name("operator")?);
            let key = field_key(context, left)?;
            let long = matches!(field_of(context, &key)?.kind, Type::Primitive("long"));
            match operator {
                "+=" | "-=" => one(context, right, long).then_some(key),
                "=" if right.kind() == "binary_expression" => {
                    let symbol = context.text(right.child_by_field_name("operator")?);
                    let read = field_key(context, unwrap(right.child_by_field_name("left")?));
                    let added = one(context, unwrap(right.child_by_field_name("right")?), long);
                    (matches!(symbol, "+" | "-") && read.as_ref() == Some(&key) && added).then_some(key)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether a value is the constant javac loads with one instruction next to the add: 1 or -1, or only 1 for a long.
fn one(context: &Context, value: Node, long: bool) -> bool {
    let value = unwrap(value);
    let text = context.text(value).replace(char::is_whitespace, "");
    let named = match value.kind() {
        "identifier" | "field_access" => {
            let key = field_key(context, value).filter(|_| context.resolver.constant_field(value));
            let stored = key.and_then(|key| {
                super::super::observed::field_stores(context)
                    .get(&key)
                    .and_then(|values| values.first().copied())
            });
            stored.map(|stored| context.text(unwrap(stored)).replace(char::is_whitespace, ""))
        }
        _ => None,
    };
    let text = named.unwrap_or(text);
    let text = text.trim_end_matches(['l', 'L']);
    text == "1" || (!long && text == "-1")
}

fn field_of<'a>(context: &Context<'a>, key: &(String, String)) -> Option<&'a crate::java::types::model::Field> {
    context.resolver.index.field(&key.0, &key.1).map(|(_, field)| field)
}

/// Whether the value of an expression is thrown away: a statement of its own, the update of a `for`, or the body of
/// a lambda whose method returns nothing.
fn unused(context: &Context, node: Node) -> bool {
    parent(node).is_some_and(|holder| match holder.kind() {
        "lambda_expression" => {
            holder
                .child_by_field_name("body")
                .is_some_and(|body| body.id() == node.id())
                && {
                    let target = context.resolver.lambda_target(holder);
                    let method = target.and_then(|target| {
                        context
                            .resolver
                            .index
                            .functional_method(&target.erased().name())
                            .map(|(_, method)| method.returns.clone())
                    });
                    method == Some(Type::Primitive("void"))
                }
        }
        "expression_statement" => true,
        "for_statement" => holder.child_by_field_name("update").is_some_and(|_| {
            let mut cursor = holder.walk();
            holder
                .children_by_field_name("update", &mut cursor)
                .any(|update| update.id() == node.id())
        }),
        _ => false,
    })
}

pub fn check(context: &Context, node: Node, label: &str) {
    if !unused(context, node) {
        return;
    }
    let Some(key) = incremented(context, node) else { return };
    if !context.volatiles.contains(&key) {
        return;
    }
    let Some(field) = field_of(context, &key) else { return };
    if field.flags & flag::STATIC != 0 || !matches!(field.kind, Type::Primitive("int" | "long")) {
        return;
    }
    let at = parent(node)
        .filter(|holder| holder.kind() == "expression_statement")
        .unwrap_or(node);
    let message = format!(
        "Increment of volatile field {}.{} in {label}",
        names::binary(context, &key.0),
        key.1
    );
    // SpotBugs names the field under the class whose method makes the increment, not the class that declares it.
    let signature = label.split('(').next().unwrap_or_default();
    let accessing = signature
        .strip_prefix("new ")
        .unwrap_or_else(|| signature.rsplit_once('.').map_or("", |(class, _)| class));
    let place = format!("member:{accessing}.{}", key.1);
    let arguments = vec![
        format!("{}.{}", names::binary(context, &key.0), key.1),
        label.to_string(),
    ];
    context.report_listed(
        "VO_VOLATILE_INCREMENT",
        at,
        context.line(at),
        message,
        place,
        2,
        arguments,
    );
}
