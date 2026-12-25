//! Where a text sits: the owner of the value it is part of, and whether that is a color position, a style object
//! or a place colors are not looked for.
use crate::typescript::rules::react::styling::objects::literal_text;
use crate::typescript::rules::support::view::Node;

const CSS_TAG_ROOTS: [&str; 4] = ["styled", "css", "keyframes", "createGlobalStyle"];
const STYLE_CALL_ROOTS: [&str; 7] = [
    "styled",
    "css",
    "keyframes",
    "createGlobalStyle",
    "StyleSheet",
    "makeStyles",
    "createStyles",
];
const STYLE_ATTRIBUTES: [&str; 3] = ["style", "sx", "css"];
const COLOR_PROPERTIES: [&str; 9] = [
    "color",
    "backgroundColor",
    "background",
    "borderColor",
    "fill",
    "stroke",
    "outlineColor",
    "textDecorationColor",
    "caretColor",
];
const STYLE_TYPE_NAMES: [&str; 10] = [
    "CSSProperties",
    "CSSObject",
    "CSSInterpolation",
    "StyleProp",
    "ViewStyle",
    "TextStyle",
    "ImageStyle",
    "SxProps",
    "SystemStyleObject",
    "CSS.Properties",
];
const PASS_THROUGH: [&str; 6] = [
    "ConditionalExpression",
    "LogicalExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "JSXExpressionContainer",
];
const STYLE_PASS_PARENTS: [&str; 6] = [
    "ObjectExpression",
    "ArrayExpression",
    "SpreadElement",
    "JSXExpressionContainer",
    "ConditionalExpression",
    "LogicalExpression",
];
const NOT_A_VALUE_PARENT: [&str; 5] = [
    "ImportDeclaration",
    "ExportNamedDeclaration",
    "ExportAllDeclaration",
    "ImportExpression",
    "TSLiteralType",
];

#[derive(Default)]
pub struct Position {
    pub color_position: bool,
    pub color_attribute: bool,
    pub style: bool,
    pub skipped: bool,
}

#[derive(PartialEq)]
enum Verdict {
    Pass,
    Yes,
    No,
}

/// `chainRootName`.
fn chain_root_name(node: Node) -> Option<String> {
    let mut current = node;
    loop {
        current = match current.kind() {
            "MemberExpression" => current.node("object")?,
            "CallExpression" => current.node("callee")?,
            "Identifier" => return current.name().map(|name| name.into_owned()),
            _ => return None,
        };
    }
}

fn root_is(node: Node, roots: &[&str]) -> bool {
    chain_root_name(node).is_some_and(|name| roots.contains(&name.as_str()))
}

/// `camelCase`.
fn camel_case(name: &str) -> String {
    let mut out = String::new();
    let mut characters = name.chars().peekable();
    while let Some(character) = characters.next() {
        match (character, characters.peek()) {
            ('-', Some(next)) if next.is_ascii_lowercase() => {
                out.push(next.to_ascii_uppercase());
                characters.next();
            }
            _ => out.push(character),
        }
    }
    out
}

/// `propertyKeyName`.
fn property_key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(|name| name.into_owned());
    }
    key.is("Literal").then(|| literal_text(key))
}

/// `STYLE_TYPE.test(getText(annotation))`: a style type name between word boundaries.
fn is_style_type(source: &str, annotation: Option<Node>) -> bool {
    let Some(annotation) = annotation else { return false };
    let Some(text) = source.get(annotation.start() as usize..annotation.end() as usize) else {
        return false;
    };
    let bytes = text.as_bytes();
    let word = |at: Option<&u8>| at.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    STYLE_TYPE_NAMES.iter().any(|name| {
        text.match_indices(name).any(|(at, _)| {
            !word(at.checked_sub(1).and_then(|before| bytes.get(before))) && !word(bytes.get(at + name.len()))
        })
    })
}

fn style_verdict(source: &str, parent: Node, child: Node) -> Verdict {
    if parent.is("Property") {
        return if parent.node("value") == Some(child) {
            Verdict::Pass
        } else {
            Verdict::No
        };
    }
    if STYLE_PASS_PARENTS.contains(&parent.kind()) {
        return Verdict::Pass;
    }
    owner_verdict(source, parent, child)
}

fn owner_verdict(source: &str, parent: Node, child: Node) -> Verdict {
    let yes = |holds: bool| if holds { Verdict::Yes } else { Verdict::No };
    match parent.kind() {
        "TSAsExpression" | "TSSatisfiesExpression" => {
            if is_style_type(source, parent.node("typeAnnotation")) {
                Verdict::Yes
            } else {
                Verdict::Pass
            }
        }
        "JSXAttribute" => yes(jsx_name(parent).is_some_and(|name| STYLE_ATTRIBUTES.contains(&name.as_str()))),
        "CallExpression" => yes(parent.nodes("arguments").contains(&child)
            && parent
                .node("callee")
                .is_some_and(|callee| root_is(callee, &STYLE_CALL_ROOTS))),
        "VariableDeclarator" => yes(is_style_type(
            source,
            parent.node("id").and_then(|id| id.node("typeAnnotation")),
        )),
        _ => Verdict::No,
    }
}

fn is_style_object(source: &str, object: Node) -> bool {
    let mut child = object;
    for parent in object.ancestors() {
        match style_verdict(source, parent, child) {
            Verdict::Pass => child = parent,
            verdict => return verdict == Verdict::Yes,
        }
    }
    false
}

/// `nameOf` of an attribute's name: a plain JSX name.
fn jsx_name(attribute: Node) -> Option<String> {
    attribute
        .node("name")
        .and_then(|name| name.name())
        .map(|name| name.into_owned())
}

/// `valueOwner`: the first ancestor that is not a pass-through wrapper, and the node just below it.
fn value_owner(node: Node) -> (Option<Node>, Node) {
    let start = if node.is("TemplateElement") {
        node.parent().unwrap_or(node)
    } else {
        node
    };
    let mut child = start;
    for parent in start.ancestors() {
        if !PASS_THROUGH.contains(&parent.kind()) {
            return (Some(parent), child);
        }
        child = parent;
    }
    (None, child)
}

fn is_non_color_attribute(name: &str) -> bool {
    matches!(
        name,
        "href" | "to" | "id" | "htmlFor" | "xlinkHref" | "src" | "name" | "key"
    ) || name.starts_with("aria-")
}

const ARTWORK_ATTRIBUTES: [&str; 5] = ["fill", "stroke", "stopColor", "floodColor", "lightingColor"];

fn element_name(opening: Node) -> Option<String> {
    opening
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name.name())
        .map(|name| name.into_owned())
}

/// Not in the rule as first written: a paint attribute of an element inside `<svg>` is part of the drawing
/// (an illustration, a logo, a gradient stop), and `<meta content>` needs a literal.
fn is_artwork_attribute(attribute: Node, name: Option<&str>) -> bool {
    let Some(opening) = attribute.parent().filter(|parent| parent.is("JSXOpeningElement")) else {
        return false;
    };
    let Some(tag) = element_name(opening) else { return false };
    if name == Some("content") {
        return tag == "meta";
    }
    let intrinsic = tag.starts_with(|first: char| first.is_ascii_lowercase());
    let in_svg = opening.ancestors().skip(1).any(|ancestor| {
        ancestor.is("JSXElement") && ancestor.node("openingElement").and_then(element_name).as_deref() == Some("svg")
    });
    name.is_some_and(|name| ARTWORK_ATTRIBUTES.contains(&name)) && intrinsic && in_svg
}

/// `positionOf`.
pub fn position_of(source: &str, node: Node) -> Position {
    let (owner, child) = value_owner(node);
    let Some(owner) = owner else { return Position::default() };
    if owner.is("JSXAttribute") {
        let name = jsx_name(owner);
        let colored = name.as_deref().is_some_and(|name| COLOR_PROPERTIES.contains(&name));
        return Position {
            color_position: colored,
            color_attribute: colored,
            style: name.as_deref().is_some_and(|name| STYLE_ATTRIBUTES.contains(&name)),
            skipped: name.as_deref().is_some_and(is_non_color_attribute)
                || is_artwork_attribute(owner, name.as_deref()),
        };
    }
    if owner.is("Property") {
        let is_value = owner.node("value") == Some(child);
        let colored = is_value
            && property_key_name(owner).is_some_and(|key| COLOR_PROPERTIES.contains(&camel_case(&key).as_str()));
        return Position {
            color_position: colored,
            color_attribute: false,
            style: is_value && owner.parent().is_some_and(|object| is_style_object(source, object)),
            skipped: owner.node("key") == Some(child) && !owner.flag("computed"),
        };
    }
    Position {
        skipped: NOT_A_VALUE_PARENT.contains(&owner.kind()),
        ..Position::default()
    }
}

/// `isCssTemplate`: a text of a template tagged `styled`, `css`, `keyframes` or `createGlobalStyle`.
pub fn is_css_template(node: Node) -> bool {
    if !node.is("TemplateElement") {
        return false;
    }
    let Some(template) = node.parent() else { return false };
    let Some(tagged) = template.parent().filter(|parent| parent.is("TaggedTemplateExpression")) else {
        return false;
    };
    tagged.node("quasi") == Some(template) && tagged.node("tag").is_some_and(|tag| root_is(tag, &CSS_TAG_ROOTS))
}
