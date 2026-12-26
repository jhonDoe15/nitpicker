//! `field-visitor.mts`: the row fields an expression reads, through the row parameters and the names destructured
//! from them.
use crate::typescript::rules::queries::js_patterns::member_name;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::view::Node;

pub const FIELD_METHODS: [&str; 8] = [
    "localeCompare",
    "getTime",
    "valueOf",
    "startsWith",
    "endsWith",
    "includes",
    "toLowerCase",
    "toUpperCase",
];

/// The names a callback binds to its rows: whole rows, and fields destructured from them.
#[derive(Default)]
pub struct Bound<'s> {
    pub elements: Vec<String>,
    pub destructured: Vec<(String, Field<'s>)>,
}

/// A field, by the row or row pattern it is read from.
#[derive(Clone)]
pub struct Field<'s> {
    pub owner: Node<'s>,
    pub name: String,
}

impl<'s> Bound<'s> {
    pub fn is_element(&self, name: &str) -> bool {
        self.elements.iter().any(|element| element == name)
    }

    fn destructured(&self, name: &str) -> Option<Field<'s>> {
        self.destructured
            .iter()
            .rev()
            .find(|(bound, _)| bound == name)
            .map(|(_, field)| field.clone())
    }
}

pub struct Rooted<'s> {
    pub root: Node<'s>,
    pub first: Node<'s>,
    pub computed: bool,
    pub chain: Vec<Node<'s>>,
}

/// `rootOf`: the members of a member chain, outermost first, and what the innermost one reads from.
pub fn root_of(member: Node) -> Rooted {
    let mut chain = vec![member];
    while let Some(object) = chain
        .last()
        .and_then(|current| current.node("object"))
        .map(unwrapped)
        .filter(|object| object.is("MemberExpression"))
    {
        chain.push(object);
    }
    let first = *chain.last().unwrap_or(&member);
    let computed = chain.iter().any(|current| {
        current.flag("computed") && !current.node("property").is_some_and(|property| property.is("Literal"))
    });
    let root = first.node("object").map_or(first, unwrapped);
    Rooted {
        root,
        first,
        computed,
        chain,
    }
}

fn root_field<'s>(root: Node<'s>, first: Node<'s>, bound: &Bound<'s>) -> Option<Field<'s>> {
    let name = root.name().filter(|_| root.is("Identifier"))?;
    let read = || {
        member_name(first)
            .filter(|_| bound.is_element(&name))
            .map(|name| Field { owner: root, name })
    };
    bound.destructured(&name).or_else(read)
}

fn plain_field_receiver(node: Node) -> Option<Node> {
    if !node.is("CallExpression") || !node.nodes("arguments").is_empty() {
        return None;
    }
    let callee = unwrapped(node.node("callee")?);
    let method = member_name(callee).filter(|_| callee.is("MemberExpression"))?;
    FIELD_METHODS
        .contains(&method.as_str())
        .then(|| callee.node("object").map(unwrapped))
        .flatten()
}

/// `fieldOf`: the row field an expression reads, possibly through argument-less string and date methods.
pub fn field_of<'s>(node: Node<'s>, bound: &Bound<'s>) -> Option<Field<'s>> {
    let mut target = unwrapped(node);
    while let Some(next) = plain_field_receiver(target) {
        target = next;
    }
    if target.is("Identifier") {
        return target.name().and_then(|name| bound.destructured(&name));
    }
    if !target.is("MemberExpression") {
        return None;
    }
    let rooted = root_of(target);
    if rooted.computed {
        None
    } else {
        root_field(rooted.root, rooted.first, bound)
    }
}
