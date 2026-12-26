//! A pattern compared with a node of the file: same kind and same fields, where a metavariable of the pattern
//! takes any node (`$X`) or any run of list items (`$$$X`), and the same name twice must take the same text.
use crate::typescript::rules::support::view::{Node, Value, View};

pub enum Meta<'p> {
    One(&'p str),
    Many(&'p str),
}

/// The file's nodes each metavariable took, by name, as node indices of the file's view.
pub type Env<'p> = Vec<(&'p str, Vec<u32>)>;

/// Fields a pattern leaves out when it does not write them: type annotations and decorators.
const UNWRITTEN: &[&str] = &[
    "typeAnnotation",
    "typeArguments",
    "typeParameters",
    "returnType",
    "decorators",
    "superTypeArguments",
    "implements",
    "accessibility",
];

fn named(name: &str) -> Option<Meta<'_>> {
    let (rest, many) = match name.strip_prefix("$$$") {
        Some(rest) => (rest, true),
        None => (name.strip_prefix('$')?, false),
    };
    let valid = rest.starts_with(|first: char| first.is_ascii_uppercase() || first == '_')
        && rest
            .chars()
            .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    valid.then_some(if many { Meta::Many(rest) } else { Meta::One(rest) })
}

/// The metavariable a pattern node is, if it is one: a name, or a type, statement, property, class field, JSX
/// attribute or JSX child that holds nothing but a name.
pub fn meta(node: Node<'_>) -> Option<Meta<'_>> {
    let inner = |key: &str| node.node(key).and_then(meta);
    let empty = |key: &str| matches!(node.get(key), Value::Null);
    match node.kind() {
        "Identifier" if !bare(node) => None,
        "Identifier" | "JSXIdentifier" => name_meta(node),
        "JSXText" => match node.view.text(node.get("value"))? {
            std::borrow::Cow::Borrowed(text) => named(text.trim()),
            std::borrow::Cow::Owned(_) => None,
        },
        "TSTypeReference" if empty("typeArguments") => inner("typeName"),
        "ExpressionStatement" | "JSXExpressionContainer" => inner("expression"),
        "Property" if node.flag("shorthand") => inner("key"),
        "PropertyDefinition" if empty("value") && empty("typeAnnotation") && !node.flag("computed") => inner("key"),
        "JSXAttribute" if empty("value") => inner("name"),
        _ => None,
    }
}

fn name_meta(node: Node<'_>) -> Option<Meta<'_>> {
    match node.view.text(node.get("name"))? {
        std::borrow::Cow::Borrowed(name) => named(name),
        std::borrow::Cow::Owned(_) => None,
    }
}

/// An identifier with nothing but its name: no type annotation, `?` or decorator.
fn bare(node: Node) -> bool {
    matches!(node.get("typeAnnotation"), Value::Null) && !node.flag("optional") && node.nodes("decorators").is_empty()
}

/// The kind a pattern's root matches, or none when it is a metavariable and matches any kind.
pub fn kind(root: Node<'_>) -> Option<&str> {
    meta(root).is_none().then(|| root.kind())
}

pub struct Compare;

impl Compare {
    fn bind<'p>(view: &View, name: &'p str, taken: Vec<u32>, env: &mut Env<'p>) -> bool {
        if name == "_" {
            return true;
        }
        if let Some((_, earlier)) = env.iter().find(|(seen, _)| *seen == name) {
            return earlier.len() == taken.len()
                && earlier
                    .iter()
                    .zip(&taken)
                    .all(|(left, right)| same(view.at(*left), view.at(*right)));
        }
        env.push((name, taken));
        true
    }

    pub fn node<'p>(&self, pattern: Node<'p>, node: Node, env: &mut Env<'p>) -> bool {
        match meta(pattern) {
            Some(Meta::One(name) | Meta::Many(name)) => return Self::bind(node.view, name, vec![node.index], env),
            None => {}
        }
        if pattern.kind() != node.kind() {
            return false;
        }
        if pattern.is("Identifier")
            && let Some(Meta::One(name) | Meta::Many(name)) = name_meta(pattern)
        {
            let rest = pattern.fields().filter(|(key, _)| *key != "name").collect::<Vec<_>>();
            return Self::bind(node.view, name, vec![node.index], env)
                && rest
                    .into_iter()
                    .all(|(key, value)| self.field(pattern, key, value, node, env));
        }
        let literal = pattern.is("Literal") || pattern.is("TemplateElement");
        pattern
            .fields()
            .all(|(key, value)| (literal && key == "raw") || self.field(pattern, key, value, node, env))
    }

    fn field<'p>(&self, pattern: Node<'p>, key: &str, value: Value, node: Node, env: &mut Env<'p>) -> bool {
        let unwritten = UNWRITTEN.contains(&key)
            && match value {
                Value::Null => true,
                Value::List(start, end) => start == end,
                _ => false,
            };
        unwritten || self.value(pattern, value, node, node.get(key), env)
    }

    fn value<'p>(&self, pattern: Node<'p>, written: Value, node: Node, found: Value, env: &mut Env<'p>) -> bool {
        match (written, found) {
            (Value::Node(left), Value::Node(right)) => self.node(pattern.view.at(left), node.view.at(right), env),
            (Value::List(..), Value::List(..)) => {
                self.list(pattern, pattern.view.items(written), node, node.view.items(found), env)
            }
            (Value::Text(..), Value::Text(..)) => pattern.view.text(written) == node.view.text(found),
            (Value::Number(left), Value::Number(right)) => left == right || (left.is_nan() && right.is_nan()),
            (left, right) => left == right,
        }
    }

    fn list<'p>(&self, pattern: Node<'p>, written: &[Value], node: Node, found: &[Value], env: &mut Env<'p>) -> bool {
        let Some((first, rest)) = written.split_first() else {
            return found.is_empty();
        };
        if let Value::Node(index) = first
            && let Some(Meta::Many(name)) = meta(pattern.view.at(*index))
        {
            let nodes = |taken: &[Value]| {
                taken
                    .iter()
                    .filter_map(|item| match item {
                        Value::Node(index) => Some(*index),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            if rest.is_empty() {
                return Self::bind(node.view, name, nodes(found), env);
            }
            let fixed = rest
                .iter()
                .filter(|item| {
                    !matches!(
                        item,
                        Value::Node(index) if matches!(meta(pattern.view.at(*index)), Some(Meta::Many(_)))
                    )
                })
                .count();
            for split in 0..=found.len().saturating_sub(fixed) {
                let mark = env.len();
                if Self::bind(node.view, name, nodes(&found[..split]), env)
                    && self.list(pattern, rest, node, &found[split..], env)
                {
                    return true;
                }
                env.truncate(mark);
            }
            return false;
        }
        let Some((head, tail)) = found.split_first() else {
            return false;
        };
        let mark = env.len();
        if self.value(pattern, *first, node, *head, env) && self.list(pattern, rest, node, tail, env) {
            return true;
        }
        env.truncate(mark);
        false
    }
}

/// Whether two nodes of the file are the same code: same kinds and fields, whatever their spacing, quotes or
/// parentheses.
pub fn same(left: Node, right: Node) -> bool {
    if left.kind() != right.kind() {
        return false;
    }
    let literal = left.is("Literal") || left.is("TemplateElement");
    let equal = |one: Value, other: Value| match (one, other) {
        (Value::Node(one), Value::Node(other)) => same(left.view.at(one), right.view.at(other)),
        (Value::List(..), Value::List(..)) => {
            let (one, other) = (left.view.items(one), right.view.items(other));
            one.len() == other.len()
                && one.iter().zip(other).all(|(one, other)| match (one, other) {
                    (Value::Node(one), Value::Node(other)) => same(left.view.at(*one), right.view.at(*other)),
                    (one, other) => one == other,
                })
        }
        (Value::Text(..), Value::Text(..)) => left.view.text(one) == right.view.text(other),
        (one, other) => one == other,
    };
    left.fields()
        .all(|(key, value)| (literal && key == "raw") || equal(value, right.get(key)))
}
