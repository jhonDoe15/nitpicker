//! What an element holds: `hasAccessibleChild`, `getAccessibleChildText`, `mayHaveAccessibleLabel` and
//! `mayContainChildComponent`, with `minimatch` for the only patterns the preset gives them.
use super::state::is_hidden;
use crate::typescript::rules::jsx_a11y::props::extract::text_of;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{Prop, element_type, get_prop, has_any_prop, literal_prop_value, prop_name, prop_value};
use crate::typescript::rules::support::view::Node;

/// The message components of react-intl and react-i18next, which render translated text. Not in
/// eslint-plugin-jsx-a11y-x, which takes them for controls under the preset's `[A-Z]*` control pattern.
const MESSAGE_COMPONENTS: [&str; 3] = ["FormattedMessage", "FormattedHTMLMessage", "Trans"];
const PUNCTUATION: [char; 9] = [',', '.', '?', '¿', '!', '‽', '¡', ';', ':'];

/// `\s` of a JavaScript regular expression, which `trim` removes too.
pub fn is_js_space(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}')
        || matches!(character, '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

/// `minimatch(name, pattern)` for a plain name or the preset's `[A-Z]*`.
pub fn matches_pattern(name: &str, pattern: &str) -> bool {
    match pattern {
        "[A-Z]*" => name.starts_with(|first: char| first.is_ascii_uppercase()) && !name.contains('/'),
        _ => name == pattern,
    }
}

fn opening<'v>(element: Node<'v>) -> Result<Node<'v>, Unsure> {
    element.node("openingElement").ok_or(Unsure)
}

/// `hasAccessibleChild` of a `JSXElement`.
pub fn has_accessible_child(element: Node) -> Result<bool, Unsure> {
    for child in element.nodes("children") {
        let accessible = match child.kind() {
            "JSXText" => !text_of(child, "value")?.is_empty(),
            "JSXElement" => {
                let opening = opening(child)?;
                !is_hidden(&element_type(opening)?, &opening.nodes("attributes"))?
            }
            "JSXExpressionContainer" => match child.node("expression") {
                Some(expression) if expression.is("Identifier") => text_of(expression, "name")? != "undefined",
                _ => true,
            },
            _ => false,
        };
        if accessible {
            return Ok(true);
        }
    }
    has_any_prop(&opening(element)?.nodes("attributes"), &["dangerouslySetInnerHTML", "children"])
}

/// `standardizeSpaceAndCase`.
fn standardized(text: &str) -> String {
    let stripped: String = js_trim(text).chars().filter(|character| !PUNCTUATION.contains(character)).collect();
    let characters: Vec<char> = stripped.chars().collect();
    let mut collapsed = String::with_capacity(stripped.len());
    let mut at = 0;
    while at < characters.len() {
        let run = characters[at..].iter().take_while(|character| is_js_space(**character)).count();
        if run > 1 {
            collapsed.push(' ');
            at += run;
        } else {
            collapsed.push(characters[at]);
            at += 1;
        }
    }
    collapsed.to_lowercase()
}

fn label_text(value: V) -> Result<Option<String>, Unsure> {
    match value {
        V::Str(text) if !text.is_empty() => Ok(Some(standardized(&text))),
        value if value.truthy() => Err(Unsure),
        _ => Ok(None),
    }
}

/// `getAccessibleChildText` of a `JSXElement`.
pub fn accessible_text(element: Node) -> Result<String, Unsure> {
    let opening = opening(element)?;
    let attributes = opening.nodes("attributes");
    if let Some(text) = label_text(literal_prop_value(get_prop(&attributes, "aria-label")?)?)? {
        return Ok(text);
    }
    let alt = literal_prop_value(get_prop(&attributes, "alt")?)?;
    let kind = element_type(opening)?;
    if kind == "img"
        && let Some(text) = label_text(alt)?
    {
        return Ok(text);
    }
    if is_hidden(&kind, &attributes)? {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for child in element.nodes("children") {
        parts.push(match child.kind() {
            "JSXText" => text_of(child, "value")?,
            "JSXElement" => accessible_text(child)?,
            _ => String::new(),
        });
    }
    Ok(standardized(&parts.join(" ")))
}

fn trimmed_truthy(value: &V) -> bool {
    match value {
        V::Str(text) => !js_trim(text).is_empty(),
        other => other.truthy(),
    }
}

fn has_labelling_prop(opening: Node, extra: &[&str]) -> Result<bool, Unsure> {
    for attribute in opening.nodes("attributes") {
        if !attribute.is("JSXAttribute") {
            return Ok(true);
        }
        let name = prop_name(attribute)?;
        let labelling = ["alt", "aria-label", "aria-labelledby"].contains(&name.as_str()) || extra.contains(&name.as_str());
        if labelling && trimmed_truthy(&prop_value(Some(Prop::Attribute(attribute)))?) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_component_name(name: &str) -> bool {
    name.chars().next().is_some_and(|first| first.len_utf16() > 1 || first.to_uppercase().eq(std::iter::once(first)))
}

/// `mayHaveAccessibleLabel`, with no extra labelling props, and a message component taken for text.
pub fn may_have_label(node: Node, depth: usize, max_depth: usize, controls: &[&str]) -> Result<bool, Unsure> {
    if depth > max_depth {
        return Ok(false);
    }
    match node.kind() {
        "JSXExpressionContainer" => return Ok(true),
        "JSXText" if !js_trim(&text_of(node, "value")?).is_empty() => return Ok(true),
        _ => {}
    }
    if let Some(opening) = node.node("openingElement") {
        if has_labelling_prop(opening, &[])? {
            return Ok(true);
        }
        if node.is("JSXElement") && node.nodes("children").is_empty() {
            let name = element_type(opening)?;
            let control = controls.iter().any(|control| matches_pattern(&name, control));
            if is_component_name(&name) && (!control || MESSAGE_COMPONENTS.contains(&name.as_str())) {
                return Ok(true);
            }
        }
    }
    for child in node.nodes("children") {
        if may_have_label(child, depth + 1, max_depth, controls)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `mayContainChildComponent`: an expression child, or a descendant element of the name, within the depth.
pub fn may_contain(node: Node, component: &str, depth: usize, max_depth: usize) -> Result<bool, Unsure> {
    if depth > max_depth {
        return Ok(false);
    }
    for child in node.nodes("children") {
        if child.is("JSXExpressionContainer") {
            return Ok(true);
        }
        if child.is("JSXElement")
            && let Some(opening) = child.node("openingElement")
            && matches_pattern(&element_type(opening)?, component)
        {
            return Ok(true);
        }
        if may_contain(child, component, depth + 1, max_depth)? {
            return Ok(true);
        }
    }
    Ok(false)
}
