//! `extractMessages` of eslint-plugin-formatjs 8.1.1 (MIT), once per file for every rule: the message descriptors of
//! `defineMessages`, `defineMessage`, the format functions and `<FormattedMessage>`, with the static text of each
//! descriptor's `defaultMessage` and `description`. Each site records how it matched, so a rule that reads the
//! plugin's settings differently (`enforce-placeholders` leaves declarations out, `no-missing-icu-plural-one-placeholders`
//! reads no additional names) skips the sites it would not have found.
use super::super::support::view::{Node, Value};

const FORMAT_FUNCTIONS: [&str; 3] = ["$formatMessage", "formatMessage", "$t"];
const COMPONENT: &str = "FormattedMessage";
const DEFAULT_MESSAGE: &str = "defaultMessage";
const DESCRIPTION: &str = "description";
const EXPRESSION: &str = "expression";
const LITERAL: &str = "Literal";
const OBJECT: &str = "ObjectExpression";
const PROPERTY: &str = "Property";
/// What the plugin throws for a tagged template with substitutions in a message property.
pub const TAGGED_TEMPLATE: &str = "Tagged template expression must be no substitution";

/// The plugin's `additionalFunctionNames` and `additionalComponentNames` settings.
#[derive(Default)]
pub struct Names {
    pub functions: Vec<String>,
    pub components: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    /// `defineMessages` or `defineMessage`.
    Declaration,
    /// A format function or message component, and whether only an additional name matched it.
    Use { additional: bool },
}

/// One message descriptor as the plugin reads it.
pub struct Message<'v> {
    /// The descriptor: an object expression, or the component's opening element.
    pub descriptor: Node<'v>,
    pub text: Option<String>,
    /// The value of `defaultMessage`, when the descriptor has the property with a value.
    pub node: Option<Node<'v>>,
    pub description: Option<String>,
    pub description_node: Option<Node<'v>>,
    /// The values: the call's second argument, or the component's `values={{...}}` object.
    pub values: Option<Node<'v>>,
}

impl<'v> Message<'v> {
    /// The text and its node, for a message the ICU rules read: a non-empty static `defaultMessage`.
    pub fn icu(&self) -> Option<(&str, Node<'v>)> {
        self.text.as_deref().filter(|text| !text.is_empty()).zip(self.node)
    }
}

/// A call or opening element the plugin finds messages on, or the error its extraction throws there.
pub struct Site<'v> {
    pub node: Node<'v>,
    pub origin: Origin,
    pub messages: Result<Vec<Message<'v>>, &'static str>,
}

/// The sites of a file, in the order ESLint enters their nodes.
pub fn sites<'v>(nodes: impl Iterator<Item = Node<'v>>, names: &Names) -> Vec<Site<'v>> {
    nodes.filter_map(|node| site(node, names)).collect()
}

fn site<'v>(node: Node<'v>, names: &Names) -> Option<Site<'v>> {
    match node.kind() {
        "CallExpression" => call_site(node, names),
        "JSXOpeningElement" => component_site(node, names),
        _ => None,
    }
}

fn is_given(name: &str, base: &[&str], additional: &[String]) -> Option<Origin> {
    if base.contains(&name) {
        return Some(Origin::Use { additional: false });
    }
    additional
        .iter()
        .any(|given| given == name)
        .then_some(Origin::Use { additional: true })
}

fn call_site<'v>(node: Node<'v>, names: &Names) -> Option<Site<'v>> {
    let arguments = node.list("arguments");
    let first = arguments
        .first()
        .copied()
        .flatten()
        .filter(|first| !first.is("SpreadElement"))?;
    let callee = callee_name(node.node("callee")?)?;
    if callee == "defineMessages" {
        let messages = object(first).map_or(Ok(Vec::new()), declared_messages);
        return Some(Site {
            node,
            origin: Origin::Declaration,
            messages,
        });
    }
    let origin = if callee == "defineMessage" {
        Some(Origin::Declaration)
    } else {
        is_given(&callee, &FORMAT_FUNCTIONS, &names.functions)
    }?;
    let values = arguments.get(1).copied().flatten();
    let spread = values.is_some_and(|values| values.is("SpreadElement"));
    match described(first)? {
        Err(thrown) => Some(Site {
            node,
            origin,
            messages: Err(thrown),
        }),
        Ok(_) if spread => None,
        Ok(message) => Some(Site {
            node,
            origin,
            messages: Ok(vec![Message { values, ..message }]),
        }),
    }
}

/// `getCalleeName`: an identifier, or a member's property when it is an identifier, computed or not.
fn callee_name(callee: Node) -> Option<String> {
    match callee.kind() {
        "Identifier" => callee.text("name").map(|name| name.into_owned()),
        "MemberExpression" => callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.text("name"))
            .map(|name| name.into_owned()),
        _ => None,
    }
}

fn is_type_wrapper(node: Node) -> bool {
    matches!(
        node.kind(),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" | "TSTypeAssertion"
    )
}

/// `unwrapObjectExpression`: the object under TypeScript's expression wrappers.
fn object(node: Node) -> Option<Node> {
    match node.kind() {
        OBJECT => Some(node),
        _ if is_type_wrapper(node) => object(node.node(EXPRESSION)?),
        _ => None,
    }
}

fn declared_messages<'v>(object: Node<'v>) -> Result<Vec<Message<'v>>, &'static str> {
    let values = object
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is(PROPERTY))
        .filter_map(|property| property.node("value"));
    values.filter_map(described).collect()
}

/// The plugin's name of a property key, which ignores `computed`: an identifier's name or a literal's text.
fn key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    match key.kind() {
        "Identifier" => key.text("name").map(|name| name.into_owned()),
        LITERAL => key.text("value").map(|value| value.into_owned()),
        _ => None,
    }
}

/// `extractMessageDescriptor`: the descriptor an expression unwraps to, if any.
fn described(expression: Node) -> Option<Result<Message, &'static str>> {
    let descriptor = object(expression)?;
    let mut message = Message {
        descriptor,
        text: None,
        node: None,
        description: None,
        description_node: None,
        values: None,
    };
    for property in descriptor
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is(PROPERTY))
    {
        let Some(name) =
            key_name(property).filter(|name| matches!(name.as_str(), "id" | DEFAULT_MESSAGE | DESCRIPTION))
        else {
            continue;
        };
        let Some(value) = property.node("value") else { continue };
        let text = match static_text(value) {
            Ok(text) => text,
            Err(thrown) => return Some(Err(thrown)),
        };
        match name.as_str() {
            DEFAULT_MESSAGE => (message.node, message.text) = (Some(value), text),
            DESCRIPTION => (message.description_node, message.description) = (Some(value), text),
            _ => {}
        }
    }
    Some(Ok(message))
}

fn cooked(template: Node) -> Option<String> {
    let quasis = template.nodes("quasis");
    let [quasi] = quasis.as_slice() else { return None };
    match quasi.get("value") {
        Value::Node(at) => quasi.view.at(at).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

/// `getStaticStringFromMessageExpression`, which throws for a tagged template with substitutions.
pub fn static_text(node: Node) -> Result<Option<String>, &'static str> {
    Ok(match node.kind() {
        _ if is_type_wrapper(node) => return node.node(EXPRESSION).map_or(Ok(None), static_text),
        LITERAL => node.text("value").map(|value| value.into_owned()),
        "TemplateLiteral" => cooked(node),
        "TaggedTemplateExpression" => {
            let quasi = node.node("quasi").ok_or(TAGGED_TEMPLATE)?;
            if quasi.nodes("quasis").len() != 1 {
                return Err(TAGGED_TEMPLATE);
            }
            cooked(quasi)
        }
        "BinaryExpression" => concatenated(node),
        _ => None,
    })
}

/// `staticallyEvaluateStringConcat`: string literals joined by any binary operator, through type wrappers.
fn concatenated(node: Node) -> Option<String> {
    let right = operand(node.node("right")?);
    let left = operand(node.node("left")?);
    Some(left? + &right?)
}

fn operand(node: Node) -> Option<String> {
    match node.kind() {
        _ if is_type_wrapper(node) => operand(node.node(EXPRESSION)?),
        LITERAL => node.text("value").map(|value| value.into_owned()),
        "BinaryExpression" => concatenated(node),
        _ => None,
    }
}

fn component_site<'v>(node: Node<'v>, names: &Names) -> Option<Site<'v>> {
    let name = node
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))?
        .text("name")?
        .into_owned();
    let origin = is_given(&name, &[COMPONENT], &names.components)?;
    let messages = match component_message(node) {
        Ok(Some(message)) => Ok(vec![message]),
        Ok(None) => Ok(Vec::new()),
        Err(thrown) => Err(thrown),
    };
    Some(Site { node, origin, messages })
}

/// `extractMessageDescriptorFromJSXElement`. A spread attribute with no message attribute hides the message.
fn component_message(element: Node) -> Result<Option<Message>, &'static str> {
    let mut message = Message {
        descriptor: element,
        text: None,
        node: None,
        description: None,
        description_node: None,
        values: None,
    };
    let (mut spread, mut message_attribute, mut id_attribute) = (false, false, false);
    for attribute in element.nodes("attributes") {
        spread |= attribute.is("JSXSpreadAttribute");
        let Some(name) = attribute
            .node("name")
            .filter(|name| name.is("JSXIdentifier"))
            .and_then(|name| name.text("name"))
        else {
            continue;
        };
        let value = attribute.node("value");
        let text = match (name.as_ref(), value) {
            ("id" | DEFAULT_MESSAGE | DESCRIPTION, Some(value)) => {
                attribute_text(value)?.filter(|text| !text.is_empty())
            }
            _ => None,
        };
        match name.as_ref() {
            DEFAULT_MESSAGE => {
                (message_attribute, message.node) = (true, value);
                message.text = text.or(message.text);
            }
            DESCRIPTION => {
                message.description_node = value;
                message.description = text.or(message.description);
            }
            "id" => id_attribute = true,
            "values" => message.values = object_values(value).or(message.values),
            _ => {}
        }
    }
    let hidden = spread && !message_attribute && message.description_node.is_none() && !id_attribute;
    Ok((!hidden).then_some(message))
}

/// `values={{...}}`: an object written in the container, the only values the plugin reads on a component.
fn object_values(value: Option<Node>) -> Option<Node> {
    value
        .filter(|value| value.is("JSXExpressionContainer"))
        .and_then(|value| value.node(EXPRESSION))
        .filter(|values| values.is(OBJECT))
}

fn attribute_text(value: Node) -> Result<Option<String>, &'static str> {
    match value.kind() {
        LITERAL => Ok(value.text("value").map(|text| text.into_owned())),
        "JSXExpressionContainer" => value
            .node(EXPRESSION)
            .filter(|expression| !expression.is("JSXEmptyExpression"))
            .map_or(Ok(None), static_text),
        _ => Ok(None),
    }
}
