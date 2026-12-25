//! `closed/written-constants.mts`: what `typeof NAME` says about a constant: its written value, or the type it is
//! stated with.
use super::super::{Declared, Module, annotation_of, constant_value, declaration_of};
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy, Default)]
pub struct Written<'s> {
    pub value: Option<Node<'s>>,
    pub is_const: bool,
    pub stated: Option<Node<'s>>,
}

fn written_as(value: Node) -> Written {
    if !value.is("TSAsExpression") {
        return Written {
            value: Some(value),
            ..Written::default()
        };
    }
    let asserted = value.node("typeAnnotation");
    let is_const = asserted.is_some_and(|asserted| {
        asserted.is("TSTypeReference") && name_of(asserted.node("typeName")).as_deref() == Some("const")
    });
    if is_const {
        Written {
            value: value.node("expression"),
            is_const,
            stated: None,
        }
    } else {
        Written {
            stated: asserted,
            ..Written::default()
        }
    }
}

fn written_value(value: Node) -> Written {
    let checked = value.node("expression").filter(|_| value.is("TSSatisfiesExpression"));
    let Some(checked) = checked else {
        return written_as(value);
    };
    let written = written_as(checked);
    Written {
        stated: written.stated.or(value.node("typeAnnotation")),
        ..written
    }
}

/// `writtenConstant`: reads the constant that `typeof NAME` names, in the file that declares it.
pub fn written_constant(module: Module, of: Node, read: &mut dyn FnMut(Module, Written)) {
    let Some(name) = Some(unparenthesized_type(of))
        .filter(|of| of.is("TSTypeQuery"))
        .and_then(|of| of.node("exprName"))
    else {
        return;
    };
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(module, definition) = declared else {
            return;
        };
        let stated = annotation_of(definition.name);
        let value = constant_value(definition).filter(|_| stated.is_none());
        read(
            module,
            value.map_or(
                Written {
                    stated,
                    ..Written::default()
                },
                written_value,
            ),
        );
    });
}

fn is_literal(value: Node) -> bool {
    let value = if value.is("UnaryExpression") {
        value.node("argument")
    } else {
        Some(value)
    };
    value.is_some_and(|value| value.is("Literal"))
}

/// `listsLiterals`: an `as const` list or object that holds only literals.
pub fn lists_literals(written: Written) -> bool {
    let Some(value) = written.value.filter(|_| written.is_const) else {
        return false;
    };
    let is_field = |property: &Node| property.is("Property") && property.node("value").is_some_and(is_literal);
    match value.kind() {
        "ObjectExpression" => value.nodes("properties").iter().all(is_field),
        "ArrayExpression" => value
            .list("elements")
            .into_iter()
            .all(|element| element.is_some_and(is_literal)),
        _ => false,
    }
}

/// `elementType`: the type of the elements of a list type.
pub fn element_type(stated: Node) -> Option<Node> {
    let stated = unparenthesized_type(stated);
    let list = if stated.is("TSTypeOperator") {
        unparenthesized_type(stated.node("typeAnnotation")?)
    } else {
        stated
    };
    if list.is("TSArrayType") {
        return list.node("elementType");
    }
    let named = list.is("TSTypeReference")
        && matches!(
            name_of(list.node("typeName")).as_deref(),
            Some("Array" | "ReadonlyArray")
        );
    list.node("typeArguments")
        .filter(|_| named)?
        .nodes("params")
        .first()
        .copied()
}
