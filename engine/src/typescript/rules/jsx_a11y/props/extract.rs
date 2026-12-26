//! `getValue` and `getLiteralValue` of jsx-ast-utils-x 0.1.0 (`values/index.js`, `values/expressions/index.js` and
//! the extractor of each node type), over the ESTree view. Every nested value goes through `extract`, which first
//! steps into a node's `expression` field, as the JavaScript does. An unknown node type is `null` (the library logs
//! it), except at the top level, where the library throws.
use super::nonnull;
use super::value::{Got, Unsure, V, binary, joined};
use crate::typescript::rules::support::static_value::coerce::int32;
use crate::typescript::rules::support::view::{Node, Value};
use std::fmt::Write as _;

const MAX_DEPTH: usize = 200;

/// A string field, `Unsure` when it holds a lone surrogate half.
pub fn text_of(node: Node, key: &str) -> Result<String, Unsure> {
    let units = node.view.utf16(node.get(key)).ok_or(Unsure)?;
    String::from_utf16(&units).map_err(|_| Unsure)
}

fn object_text(node: Node, key: &str) -> Result<String, Unsure> {
    match node.get(key) {
        Value::Node(at) => text_of(node.view.at(at), "raw"),
        _ => Err(Unsure),
    }
}

/// `Literal.js` without the `'true'`/`'false'` reading: the literal's own value.
pub fn raw_literal(node: Node) -> Got {
    if node.has("bigint") {
        return Err(Unsure);
    }
    if let Value::Node(at) = node.get("regex") {
        return regular_expression(node.view.at(at));
    }
    Ok(match node.get("value") {
        Value::Null => V::Null,
        Value::Bool(flag) => V::Bool(flag),
        Value::Number(number) => V::Num(number),
        Value::Text(..) => V::Str(text_of(node, "value")?),
        _ => return Err(Unsure),
    })
}

/// The object of a regular expression literal: `String` writes its pattern as written and its flags in order.
fn regular_expression(regex: Node) -> Got {
    let flags = text_of(regex, "flags")?;
    if flags.chars().any(|flag| !"dgimsuvy".contains(flag)) {
        return Err(Unsure);
    }
    let ordered: String = "dgimsuvy".chars().filter(|flag| flags.contains(*flag)).collect();
    Ok(V::RegExp(format!("/{}/{ordered}", text_of(regex, "pattern")?)))
}

/// `Literal.js`: a string that reads `true` or `false` in any case is that boolean.
fn literal(node: Node) -> Got {
    Ok(match raw_literal(node)? {
        V::Str(text) if text.to_lowercase() == "true" => V::Bool(true),
        V::Str(text) if text.to_lowercase() == "false" => V::Bool(false),
        other => other,
    })
}

fn identifier(node: Node) -> Got {
    let name = text_of(node, "name")?;
    Ok(match name.as_str() {
        "Array" => V::Builtin("Array"),
        "Date" => V::Builtin("Date"),
        "Number" => V::Builtin("Number"),
        "Object" => V::Builtin("Object"),
        "String" => V::Builtin("String"),
        "Infinity" => V::Num(f64::INFINITY),
        "Math" => V::Math,
        "undefined" => V::Undefined,
        _ => V::Str(name),
    })
}

/// `getValue` of `values/index.js`, for a prop's value node.
pub fn value(node: Node) -> Got {
    match node.kind() {
        "Literal" => literal(node),
        "JSXElement" | "JSXFragment" => element(node, 0),
        "JSXExpressionContainer" => extract(node, 0),
        "JSXText" => Ok(V::Str(text_of(node, "raw")?)),
        _ => Err(Unsure),
    }
}

/// `getLiteralValue` of `values/index.js`.
pub fn literal_value(node: Node) -> Got {
    match node.kind() {
        "Literal" => literal(node),
        "JSXElement" => Ok(V::Null),
        "JSXFragment" => element(node, 0),
        "JSXExpressionContainer" => extract_literal(node),
        "JSXText" => Ok(V::Str(text_of(node, "raw")?)),
        _ => Err(Unsure),
    }
}

/// `JSXElement.js` and `JSXFragment.js`.
fn element(node: Node, depth: usize) -> Got {
    if depth > MAX_DEPTH {
        return Err(Unsure);
    }
    let children = node.nodes("children");
    let inner = || -> Result<String, Unsure> {
        let values: Result<Vec<V>, Unsure> = children
            .iter()
            .map(|child| match child.kind() {
                "JSXElement" | "JSXFragment" => element(*child, depth + 1),
                "JSXExpressionContainer" => extract(*child, depth + 1),
                "JSXText" => Ok(V::Str(text_of(*child, "raw")?)),
                "Literal" => literal(*child),
                _ => Err(Unsure),
            })
            .collect();
        Ok(joined(&values?, ""))
    };
    if node.is("JSXFragment") {
        return Ok(V::Str(if children.is_empty() {
            "<></>".into()
        } else {
            format!("<>{}</>", inner()?)
        }));
    }
    let opening = node.node("openingElement").ok_or(Unsure)?;
    let name = opening.node("name").ok_or(Unsure)?;
    let tag = match name.kind() {
        "JSXIdentifier" => text_of(name, "name")?,
        "JSXNamespacedName" => "[object Object]".into(),
        _ => "undefined".into(),
    };
    Ok(V::Str(if opening.flag("selfClosing") {
        format!("<{tag} />")
    } else {
        format!("<{tag}>{}</{tag}>", inner()?)
    }))
}

/// The expression `extract` works on: the node's `expression` field when it is a node.
fn stepped(node: Node) -> Node {
    node.node("expression").unwrap_or(node)
}

/// `extract` of `values/expressions/index.js`.
pub fn extract(node: Node, depth: usize) -> Got {
    extract_stepped(stepped(node), depth)
}

/// `extract` once it has stepped into the `expression` field: for an attribute `getProp` makes of an object
/// property, whose container holds the property's value as it is.
pub fn extract_stepped(node: Node, depth: usize) -> Got {
    if depth > MAX_DEPTH {
        return Err(Unsure);
    }
    let mut expression = node;
    let mut kind = expression.kind();
    if expression
        .node("object")
        .is_some_and(|object| object.is("TSNonNullExpression"))
    {
        kind = "TSNonNullExpression";
    }
    while kind == "TSAsExpression" {
        kind = expression.kind();
        if let Some(inner) = expression.node("expression") {
            expression = inner;
        }
    }
    let nested = |child: Node| extract(child, depth + 1);
    let nested_field = |key: &str| {
        expression
            .node(key)
            .map_or(Ok(V::Null), |child| extract(child, depth + 1))
    };
    match kind {
        "Identifier" => identifier(expression),
        "Literal" => literal(expression),
        "JSXElement" | "JSXFragment" => element(expression, depth + 1),
        "JSXText" => Ok(V::Str(text_of(expression, "raw")?)),
        "TaggedTemplateExpression" => template(expression.node("quasi").ok_or(Unsure)?),
        "TemplateLiteral" => template(expression),
        "ArrowFunctionExpression" | "FunctionExpression" => Ok(V::Closure),
        "LogicalExpression" => {
            let (left, right) = (nested_field("left")?, nested_field("right")?);
            Ok(match text_of(expression, "operator")?.as_str() {
                "&&" => {
                    if left.truthy() {
                        right
                    } else {
                        left
                    }
                }
                "??" => {
                    if left.is_nullish() {
                        right
                    } else {
                        left
                    }
                }
                _ => {
                    if left.truthy() {
                        left
                    } else {
                        right
                    }
                }
            })
        }
        "MemberExpression" => {
            let separator = if expression.flag("optional") { "?." } else { "." };
            Ok(V::Str(format!(
                "{}{separator}{}",
                nested_field("object")?.string(),
                nested_field("property")?.string()
            )))
        }
        "ChainExpression" => nested(expression.node("expression").unwrap_or(expression)),
        "CallExpression" => call(expression, depth),
        "UnaryExpression" => unary(&text_of(expression, "operator")?, || nested_field("argument")),
        "ThisExpression" => Ok(V::text("this")),
        "ConditionalExpression" => {
            let branch = if nested_field("test")?.truthy() {
                "consequent"
            } else {
                "alternate"
            };
            nested_field(branch)
        }
        "BinaryExpression" => binary(
            &text_of(expression, "operator")?,
            &nested_field("left")?,
            &nested_field("right")?,
        ),
        "ObjectExpression" => object(expression, depth).map(|()| V::Object),
        "NewExpression" => Ok(V::Object),
        "UpdateExpression" => {
            let number = nested_field("argument")?.number();
            let step = if text_of(expression, "operator")? == "++" {
                1.0
            } else {
                -1.0
            };
            Ok(V::Num(if expression.flag("prefix") {
                number + step
            } else {
                number
            }))
        }
        "ArrayExpression" => Ok(V::Array(items(expression, "elements", depth)?)),
        "SpreadElement" => Ok(V::Undefined),
        "SequenceExpression" => Ok(V::Array(items(expression, "expressions", depth)?)),
        "TSNonNullExpression" => nonnull::value(expression, 0),
        "AssignmentExpression" => {
            let operator = text_of(expression, "operator")?;
            Ok(V::Str(format!(
                "{} {operator} {}",
                nested_field("left")?.string(),
                nested_field("right")?.string()
            )))
        }
        _ => Ok(V::Null),
    }
}

fn items(node: Node, key: &str, depth: usize) -> Result<Vec<V>, Unsure> {
    node.list(key)
        .into_iter()
        .map(|item| item.map_or(Ok(V::Undefined), |item| extract(item, depth + 1)))
        .collect()
}

/// `CallExpression.js`, which `TSNonNullExpression.js` calls too.
pub fn call(node: Node, depth: usize) -> Got {
    let callee = node
        .node("callee")
        .map_or(Ok(V::Null), |callee| extract(callee, depth + 1))?;
    let arguments = items(node, "arguments", depth)?;
    let optional = if node.flag("optional") { "?." } else { "" };
    Ok(V::Str(format!(
        "{}{optional}({})",
        callee.string(),
        joined(&arguments, ", ")
    )))
}

/// `ObjectExpression.js`: computes each key and value, for the errors they may throw, and keeps nothing.
fn object(node: Node, depth: usize) -> Result<(), Unsure> {
    for property in node.nodes("properties") {
        if property.is("SpreadElement") {
            if let Some(argument) = property
                .node("argument")
                .filter(|argument| argument.is("ObjectExpression"))
            {
                object(argument, depth + 1)?;
            }
            continue;
        }
        for key in ["key", "value"] {
            if let Some(part) = property.node(key) {
                extract(part, depth + 1)?;
            }
        }
    }
    Ok(())
}

/// `UnaryExpression.js`: `delete`, `typeof` and `void` never compute their operand.
fn unary(operator: &str, argument: impl FnOnce() -> Got) -> Got {
    Ok(match operator {
        "-" => V::Num(-argument()?.number()),
        "+" => V::Num(argument()?.number()),
        "!" => V::Bool(!argument()?.truthy()),
        "~" => V::Num(f64::from(!int32(argument()?.number()))),
        "delete" => V::Bool(true),
        _ => V::Undefined,
    })
}

/// `TemplateLiteral.js`: the parts in source order, each placeholder as `{name}` or `{Type}`.
fn template(node: Node) -> Got {
    let mut parts: Vec<Node> = node
        .nodes("quasis")
        .into_iter()
        .chain(node.nodes("expressions"))
        .collect();
    parts.sort_by_key(Node::start);
    let mut text = String::new();
    for part in parts {
        match part.kind() {
            "TemplateElement" => text.push_str(&object_text(part, "value")?),
            "Identifier" => {
                let name = text_of(part, "name")?;
                text.push_str(&if name == "undefined" {
                    name
                } else {
                    format!("{{{name}}}")
                });
            }
            kind if kind.contains("Expression") => {
                let _ = write!(text, "{{{kind}}}");
            }
            _ => {}
        }
    }
    Ok(V::Str(text))
}

/// `extractLiteral` of `values/expressions/index.js`.
fn extract_literal(node: Node) -> Got {
    extract_literal_stepped(stepped(node))
}

pub fn extract_literal_stepped(expression: Node) -> Got {
    match expression.kind() {
        "Literal" => Ok(match literal(expression)? {
            V::Null => V::text("null"),
            other => other,
        }),
        "Identifier" => Ok(if identifier(expression)? == V::Undefined {
            V::Undefined
        } else {
            V::Null
        }),
        "UnaryExpression" | "UpdateExpression" => Ok(match extract(expression, 0)? {
            V::Undefined => V::Null,
            other => other,
        }),
        "ArrayExpression" => match extract(expression, 0)? {
            V::Array(values) => Ok(V::Array(values.into_iter().filter(|item| *item != V::Null).collect())),
            other => Ok(other),
        },
        "TaggedTemplateExpression" | "TemplateLiteral" | "AssignmentExpression" => extract(expression, 0),
        _ => Ok(V::Null),
    }
}
