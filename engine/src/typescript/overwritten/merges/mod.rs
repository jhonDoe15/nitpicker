//! `overwritten-merge`: a value that is made from `options.key` and then replaced by the same `options.key`, because
//! `...options` comes after it.
mod calls;
mod followed;
mod kept;
mod made;

use super::inputs::{Inputs, Part};
use crate::typescript::ParsedFile;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use made::{Made, Sought};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, LogicalOperator};
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

const COMMAND: &str = "overwritten-merge";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// One key or one spread of an object or element, in the order they are written.
enum Entry<'b> {
    Key {
        name: String,
        at: u32,
        value: Option<&'b Expression<'b>>,
    },
    Spread(&'b Expression<'b>),
}

/// The variable or path that a spread copies, also with an empty object for a missing one.
fn copied<'b>(spread: &'b Expression<'b>) -> &'b Expression<'b> {
    match spread.get_inner_expression() {
        Expression::LogicalExpression(logical)
            if logical.operator != LogicalOperator::And && made::empty(&logical.right) =>
        {
            logical.left.get_inner_expression()
        }
        inner => inner,
    }
}

fn properties<'b>(object: &'b ObjectExpression<'b>) -> Vec<Entry<'b>> {
    let entries = object.properties.iter().filter_map(|property| match property {
        ObjectPropertyKind::SpreadProperty(spread) => Some(Entry::Spread(&spread.argument)),
        ObjectPropertyKind::ObjectProperty(property) if !property.computed => {
            let name = property.key.static_name()?.as_str()?.to_string();
            Some(Entry::Key {
                name,
                at: property.key.span().start,
                value: Some(&property.value),
            })
        }
        ObjectPropertyKind::ObjectProperty(_) => None,
    });
    entries.collect()
}

fn attributes<'b>(attributes: &'b [JSXAttributeItem<'b>]) -> Vec<Entry<'b>> {
    let entries = attributes.iter().filter_map(|item| match item {
        JSXAttributeItem::SpreadAttribute(spread) => Some(Entry::Spread(&spread.argument)),
        JSXAttributeItem::Attribute(attribute) => {
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                return None;
            };
            let value = match &attribute.value {
                Some(JSXAttributeValue::ExpressionContainer(container)) => container.expression.as_expression(),
                _ => None,
            };
            Some(Entry::Key {
                name: name.name.to_string(),
                at: name.span.start,
                value,
            })
        }
    });
    entries.collect()
}

/// A spread sets the key again where it is an object that names it.
fn names(spread: &Expression, key: &str) -> bool {
    let Expression::ObjectExpression(object) = spread.get_inner_expression() else {
        return false;
    };
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) => property.key.static_name().is_some_and(|name| name == key),
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

/// A later spread of something that the value falls back from sets it as it was meant to be.
fn restored<'b>(inputs: Inputs<'_, 'b>, later: &[Entry<'b>], name: &str, value: &'b Expression<'b>) -> bool {
    later.iter().any(|entry| {
        let Entry::Spread(spread) = entry else { return false };
        let Some(mut path) = inputs.path(copied(spread)) else {
            return false;
        };
        path.push(Part::Name(name.to_string()));
        let sought = Sought::new(inputs, path, value.span().start);
        sought.of(value) == Made::Same || sought.followed.gave_up()
    })
}

fn message(inputs: &Inputs, key: &str, spread: &Expression, element: bool) -> String {
    let held = inputs.nodes.text(spread.span()).replace("?.", ".").replace('!', "");
    let written = if element {
        format!("{{...{held}}}")
    } else {
        format!("...{held}")
    };
    format!(
        "`{key}` is made from `{held}.{key}`, but `{written}` after it sets `{key}` again, so this value is thrown \
         away whenever `{held}` holds one. Move `{key}` after `{written}`."
    )
}

type Rows = BTreeMap<u32, String>;

fn found(inputs: Inputs, entries: &[Entry], element: bool, rows: &mut Rows) {
    for (index, entry) in entries.iter().enumerate() {
        let Entry::Key {
            name,
            at,
            value: Some(value),
        } = entry
        else {
            continue;
        };
        let later = &entries[index + 1..];
        let again = later.iter().any(|entry| match entry {
            Entry::Key { name: other, .. } => other == name,
            Entry::Spread(spread) => names(spread, name),
        });
        if again {
            continue;
        }
        let lost = later.iter().enumerate().find_map(|(after, entry)| {
            let Entry::Spread(spread) = entry else { return None };
            let held = copied(spread);
            let mut sought = inputs.path(held)?;
            sought.push(Part::Name(name.clone()));
            let sought = Sought::new(inputs, sought, *at);
            let made = sought.of(value) == Made::Changed && !sought.followed.gave_up();
            let lost = made && sought.still_held(held.span().start);
            (lost && !restored(inputs, &later[after + 1..], name, value)).then_some(held)
        });
        if let Some(spread) = lost {
            rows.insert(*at, message(&inputs, name, spread, element));
        }
    }
}

fn rows(parsed: &ParsedFile) -> Rows {
    let nodes = Nodes::of(parsed.program);
    let inputs = Inputs { nodes: &nodes };
    let mut rows = Rows::new();
    for node in nodes.semantic.nodes().iter() {
        match node.kind() {
            AstKind::ObjectExpression(object) => found(inputs, &properties(object), false, &mut rows),
            AstKind::JSXOpeningElement(element) => found(inputs, &attributes(&element.attributes), true, &mut rows),
            _ => {}
        }
    }
    rows
}

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    let concerned = |text: &str| text.contains("...");
    each_file(
        COMMAND,
        args,
        Check {
            considered,
            concerned,
            found: |parsed| Some(rows(parsed)),
        },
    );
}
