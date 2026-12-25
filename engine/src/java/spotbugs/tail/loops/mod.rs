use super::super::assign::reach::loops_back;
use super::super::idioms::Compiled;
use super::super::{Context, folds, place};
use crate::engine::source::named_children;
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const RULE: &str = "QF_QUESTIONABLE_FOR_LOOP";

fn single<'a>(node: Node<'a>, field: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let mut parts = node.children_by_field_name(field, &mut cursor);
    let part = parts.next()?;
    parts.next().is_none().then_some(part)
}

fn local(context: &Context, node: Node) -> bool {
    node.kind() == "identifier"
        && matches!(
            context.resolver.binding(node, context.text(node)),
            Some(Binding::Local(_))
        )
}

fn initialized(context: &Context, statement: Node) -> Option<String> {
    let init = if statement.child_by_field_name("init").is_some() {
        single(statement, "init")?
    } else {
        let before = std::iter::successors(statement.prev_named_sibling(), |node| node.prev_named_sibling())
            .find(|node| !node.is_extra())?;
        if before.kind() == "expression_statement" {
            named_children(before).into_iter().find(|node| !node.is_extra())?
        } else {
            before
        }
    };
    let (name, value) = match init.kind() {
        "local_variable_declaration" => {
            let var = single(init, "declarator")?;
            (var.child_by_field_name("name")?, var.child_by_field_name("value")?)
        }
        "assignment_expression" if context.text(init.child_by_field_name("operator")?) == "=" => {
            (init.child_by_field_name("left")?, init.child_by_field_name("right")?)
        }
        _ => return None,
    };
    if name.kind() != "identifier" || local(context, unwrap(value)) {
        return None;
    }
    Some(context.text(name).to_owned())
}

fn incremented<'a>(context: &Context, statement: Node<'a>) -> Option<Node<'a>> {
    let update = single(statement, "update")?;
    let name = match update.kind() {
        "update_expression" => named_children(update).into_iter().find(|node| !node.is_extra())?,
        "assignment_expression" => {
            let op = context.text(update.child_by_field_name("operator")?);
            let amount = folds::number(context, update.child_by_field_name("right")?)?;
            if !matches!(op, "+=" | "-=") || i16::try_from(amount).is_err() {
                return None;
            }
            update.child_by_field_name("left")?
        }
        _ => return None,
    };
    let name = unwrap(name);
    (local(context, name) && context.resolver.type_of(name) == Some(Type::Primitive("int"))).then_some(name)
}

fn comparison<'a>(context: &Context, statement: Node<'a>) -> Option<Node<'a>> {
    let mut test = unwrap(statement.child_by_field_name("condition")?);
    while test.kind() == "binary_expression" {
        let op = context.text(test.child_by_field_name("operator")?);
        let left = unwrap(test.child_by_field_name("left")?);
        if matches!(op, "&&" | "||") {
            test = left;
            continue;
        }
        if !matches!(op, "<" | ">" | "<=" | ">=" | "==" | "!=") {
            return None;
        }
        let right = unwrap(test.child_by_field_name("right")?);
        let index = initialized(context, statement)?;
        let (counter, bound) = if context.text(left) == index {
            (left, right)
        } else {
            (right, left)
        };
        if context.text(counter) != index
            || !local(context, counter)
            || local(context, bound)
            || folds::number(context, bound) == Some(0)
            || context.resolver.type_of(counter) != Some(Type::Primitive("int"))
            || matches!(
                context.resolver.type_of(bound),
                Some(Type::Primitive("double" | "float" | "long"))
            )
        {
            return None;
        }
        let updated = incremented(context, statement)?;
        return (context.text(updated) != index).then_some(bound);
    }
    None
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[RULE]) {
        return;
    }
    for method in methods {
        for &node in method.nodes.iter().filter(|node| node.kind() == "for_statement") {
            let Some(bound) = comparison(context, node) else {
                continue;
            };
            if !loops_back(context, node) {
                continue;
            }
            let line = context.line(node);
            let separate = node.child_by_field_name("body").is_some_and(|body| {
                let statements = if body.kind() == "block" {
                    named_children(body)
                } else {
                    vec![body]
                };
                statements
                    .iter()
                    .any(|part| !part.is_extra() && context.line(*part) > line)
            });
            if separate {
                let label = &method.label;
                let message = format!("Complicated, subtle or wrong increment in for-loop {label}");
                context.report_listed(
                    RULE,
                    node,
                    line,
                    message,
                    place::function(label),
                    2,
                    vec![label.clone()],
                );
            }
            if folds::number(context, bound).is_some() {
                break;
            }
        }
    }
}
