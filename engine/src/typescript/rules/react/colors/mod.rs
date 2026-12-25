//! `react-no-hardcoded-colors`: color literals in strings and template texts where a theme or palette should
//! supply the color.
mod declarations;
mod find;
mod forms;
mod position;
mod text;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value};
use find::{find_color, named_color};
use position::{is_css_template, position_of};

const RULE: &str = "react-no-hardcoded-colors";

fn message(color: &str) -> String {
    format!(
        "Take the color from the theme or design-system palette (a theme token, a CSS variable, or currentColor) instead of the literal {color}. A file that defines the palette, or a theme or palette folder, takes one glob exception (for example `src/theme/**`)."
    )
}

/// The text a node holds: a string literal's value, or a template text's cooked value, else its raw one.
fn text_of(node: Node) -> Option<Vec<u32>> {
    if node.is("Literal") {
        return node
            .view
            .utf16(node.get("value"))
            .filter(|_| matches!(node.get("value"), Value::Text(..)))
            .map(|units| text::decode(&units));
    }
    let Value::Node(index) = node.get("value") else {
        return None;
    };
    let value = node.view.at(index);
    let units = [value.get("cooked"), value.get("raw")]
        .into_iter()
        .find(|field| matches!(field, Value::Text(..)))?;
    node.view.utf16(units).map(|units| text::decode(&units))
}

fn check_text(source: &str, node: Node, whole: bool) -> Option<String> {
    let characters = text_of(node)?;
    let position = position_of(source, node);
    if position.skipped {
        return None;
    }
    let named_allowed = position.color_attribute || (position.color_position && position.style);
    let context = find::Context {
        whole,
        css: is_css_template(node),
        style: position.style,
        color_position: position.color_position,
    };
    find_color(&characters, &context).or_else(|| {
        if whole && named_allowed {
            named_color(&characters)
        } else {
            None
        }
    })
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let source = context.file.text;
    let mut reports = Vec::new();
    for node in view.nodes() {
        let whole = match node.kind() {
            "Literal" => true,
            "TemplateElement" => node.parent().is_some_and(|template| template.list("quasis").len() == 1),
            _ => continue,
        };
        if let Some(color) = check_text(source, node, whole) {
            reports.push((node.start(), node.end(), message(&color)));
        }
    }
    for (start, end, text) in reports {
        context.report_range(RULE, start, Some(end), text);
    }
}
