//! typescript-eslint's `no-magic-numbers` and the ESLint core rule it hands most literals to: which number literal
//! each reports, the node it reports and the text it quotes.
use super::numbers::Number;
use super::options::Options;
use crate::typescript::rules::support::view::{Node, Value};

/// The parent as typescript-estree has it: it drops the parentheses around a type, which oxc keeps as a node.
trait Up<'v> {
    fn up(&self) -> Option<Node<'v>>;
}

impl<'v> Up<'v> for Node<'v> {
    fn up(&self) -> Option<Node<'v>> {
        self.ancestors().find(|ancestor| !ancestor.is("TSParenthesizedType"))
    }
}

pub enum Report<'v> {
    NoMagic(Node<'v>, String),
    UseConst(Node<'v>),
}

/// The unary `-` or `+` the literal is the operand of.
fn sign_of<'v>(node: Node<'v>, operators: &[&str]) -> Option<Node<'v>> {
    node.parent().filter(|parent| {
        parent.is("UnaryExpression")
            && parent
                .text("operator")
                .is_some_and(|operator| operators.contains(&operator.as_ref()))
    })
}

fn kind_of<'v>(node: Option<Node<'v>>) -> &'v str {
    node.map_or("", |node| node.kind())
}

fn literal_parent<'v>(node: Node<'v>) -> Option<Node<'v>> {
    sign_of(node, &["-", "+"]).map_or_else(|| node.up(), |sign| sign.up())
}

fn is_ts_numeric_literal_type(node: Node) -> bool {
    let node = sign_of(node, &["-"]).unwrap_or(node);
    let Some(literal_type) = node.up().filter(|parent| parent.is("TSLiteralType")) else {
        return false;
    };
    let grandparent = literal_type.up();
    kind_of(grandparent) == "TSTypeAliasDeclaration"
        || (kind_of(grandparent) == "TSUnionType"
            && kind_of(grandparent.and_then(|union| union.up())) == "TSTypeAliasDeclaration")
}

fn is_indexed_access_ancestor(start: Option<Node>) -> bool {
    let mut ancestor = start;
    while matches!(
        kind_of(ancestor.and_then(|node| node.up())),
        "TSUnionType" | "TSIntersectionType"
    ) {
        ancestor = ancestor.and_then(|node| node.up());
    }
    kind_of(ancestor.and_then(|node| node.up())) == "TSIndexedAccessType"
}

fn is_readonly_property(parent: Option<Node>) -> bool {
    parent.is_some_and(|parent| parent.is("PropertyDefinition") && parent.flag("readonly"))
}

/// The typescript-eslint rule's own answer: `Some(true)` allowed, `Some(false)` reported, `None` for the core rule.
fn typescript_answer(node: Node, value: &Number, options: &Options) -> Option<bool> {
    let normalized = if sign_of(node, &["-"]).is_some() {
        value.negated()
    } else {
        value.clone()
    };
    let parent = literal_parent(node);
    if options.ignores(&normalized) {
        Some(true)
    } else if kind_of(parent) == "TSEnumMember" {
        Some(options.ignore_enums)
    } else if is_ts_numeric_literal_type(node) {
        Some(options.ignore_numeric_literal_types)
    } else if is_indexed_access_ancestor(parent) {
        Some(options.ignore_type_indexes)
    } else if is_readonly_property(parent) {
        Some(options.ignore_readonly_class_properties)
    } else {
        None
    }
}

fn raw(node: Node) -> String {
    node.text("raw").map(|raw| raw.into_owned()).unwrap_or_default()
}

pub fn report_of<'v>(node: Node<'v>, value: &Number, options: &Options) -> Option<Report<'v>> {
    match typescript_answer(node, value, options) {
        Some(true) => None,
        Some(false) => Some(match sign_of(node, &["-"]) {
            Some(sign) => Report::NoMagic(sign, format!("-{}", raw(node))),
            None => Report::NoMagic(node, raw(node)),
        }),
        None => core_report(node, value, options),
    }
}

fn core_numeric_literal_type(full: Node) -> bool {
    let mut ancestor = full.up();
    while kind_of(ancestor.and_then(|node| node.up())) == "TSUnionType" {
        ancestor = ancestor.and_then(|node| node.up());
    }
    kind_of(ancestor.and_then(|node| node.up())) == "TSTypeAliasDeclaration"
}

/// `getStaticStringValue` of a computed key: a string, a template without expressions, or another literal's text.
fn static_text(node: Node) -> Option<String> {
    match node.kind() {
        "Literal" => {
            if let Some(regex) = node.node("regex") {
                return Some(format!("/{}/{}", regex.text("pattern")?, regex.text("flags")?));
            }
            if let Some(digits) = node.text("bigint") {
                return Some(digits.into_owned());
            }
            match node.get("value") {
                Value::Text(..) => node.text("value").map(|text| text.into_owned()),
                Value::Null => Some("null".into()),
                Value::Bool(value) => Some(value.to_string()),
                _ => None,
            }
        }
        "TemplateLiteral" => {
            let quasis = node.nodes("quasis");
            if !node.nodes("expressions").is_empty() || quasis.len() != 1 {
                return None;
            }
            match quasis[0].get("value") {
                Value::Node(index) => quasis[0].view.at(index).text("cooked").map(|text| text.into_owned()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_parse_int(callee: Node) -> bool {
    if callee.is("Identifier") {
        return callee.name().as_deref() == Some("parseInt");
    }
    let member = if callee.is("ChainExpression") {
        callee.node("expression")
    } else {
        Some(callee)
    };
    let Some(member) = member.filter(|member| member.is("MemberExpression")) else {
        return false;
    };
    let object = member.node("object");
    if !object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Number")) {
        return false;
    }
    let Some(property) = member.node("property") else {
        return false;
    };
    let name = if property.is("Identifier") && !member.flag("computed") {
        property.name().map(|name| name.into_owned())
    } else {
        static_text(property)
    };
    name.as_deref() == Some("parseInt")
}

fn is_parse_int_radix(full: Node, parent: Node) -> bool {
    parent.is("CallExpression")
        && parent.list("arguments").get(1).copied().flatten() == Some(full)
        && parent.node("callee").is_some_and(is_parse_int)
}

fn is_array_index(full: Node, parent: Node, value: &Number) -> bool {
    parent.is("MemberExpression") && parent.node("property") == Some(full) && value.is_array_index()
}

fn core_report<'v>(node: Node<'v>, value: &Number, options: &Options) -> Option<Report<'v>> {
    let (full, value, raw) = match sign_of(node, &["-", "+"]) {
        Some(sign) => {
            let operator = sign.text("operator").unwrap_or_default().into_owned();
            let value = if operator == "-" {
                value.negated()
            } else {
                value.clone()
            };
            (sign, value, format!("{operator}{}", raw(node)))
        }
        None => (node, value.clone(), raw(node)),
    };
    let parent = full.up()?;
    let skipped = options.ignores(&value)
        || (options.ignore_default_values && parent.is("AssignmentPattern") && parent.node("right") == Some(full))
        || (options.ignore_class_field_initial_values
            && parent.is("PropertyDefinition")
            && parent.node("value") == Some(full))
        || (options.ignore_enums && parent.is("TSEnumMember"))
        || (options.ignore_numeric_literal_types && core_numeric_literal_type(full))
        || (options.ignore_type_indexes && is_indexed_access_ancestor(Some(parent)))
        || (options.ignore_readonly_class_properties && is_readonly_property(Some(parent)))
        || is_parse_int_radix(full, parent)
        || parent.kind().starts_with("JSX")
        || (options.ignore_array_indexes && is_array_index(full, parent, &value));
    if skipped {
        return None;
    }
    if parent.is("VariableDeclarator") {
        let constant = parent.up().and_then(|declaration| declaration.text("kind")).as_deref() == Some("const");
        return (options.enforce_const && !constant).then_some(Report::UseConst(full));
    }
    let ok_type =
        !options.detect_objects && matches!(parent.kind(), "ObjectExpression" | "Property" | "AssignmentExpression");
    let identifier_target =
        parent.is("AssignmentExpression") && parent.node("left").is_some_and(|left| left.is("Identifier"));
    (!ok_type || identifier_target).then(|| Report::NoMagic(full, raw))
}
