//! Which props a component may read, judged from its own tree, and which props other code reads from a rendered
//! element (`child.props.title`). A prop that neither reads is dropped by the component.
use super::Analysis;
use super::imports::symbols_ahead;
use super::resolve::{referenced_symbol, target_of_symbol};
use super::sites::Elements;
use super::syntax::{callee_name, is_wrapper_call, literal_key_name, text, unwrap_expression};
use super::taken::element_reads;
use super::targets::in_documentation;
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};

/// How many variables that hold the same props are followed.
const FOLLOWED: usize = 20;

/// The names read from an object, or `all` when the code may read any of them.
#[derive(Default)]
pub struct Reads {
    all: bool,
    names: HashSet<String>,
}

impl Reads {
    fn everything() -> Reads {
        Reads {
            all: true,
            names: HashSet::new(),
        }
    }
    pub fn may_read(&self, name: &str) -> bool {
        self.all || self.names.contains(name)
    }
    pub fn reads_all(&self) -> bool {
        self.all
    }
    pub fn names(&self, name: &str) -> bool {
        self.names.contains(name)
    }
    pub fn include(&mut self, other: Reads) {
        self.names.extend(other.names);
    }
    fn add(&mut self, name: Option<String>) {
        match name {
            Some(name) => self.names.extend([name]),
            None => self.all = true,
        }
    }
}

/// What the project reads of its components from outside them.
#[derive(Default)]
pub struct OutsideReads {
    pub elements: Elements,
    /// Targets whose own type another type is made of (`ComponentProps<typeof Part>`).
    typed: HashSet<usize>,
}

pub fn is_named(table: &NodeTable, node: u32, name: &str) -> bool {
    table.kind(node) == K::IDENTIFIER && text(table, node) == name
}

pub fn below(table: &NodeTable, root: u32) -> Vec<u32> {
    let mut nodes = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        nodes.push(node);
        pending.extend(table.children(node));
    }
    nodes
}

pub fn pattern_reads(table: &NodeTable, pattern: u32, reads: &mut Reads) {
    for element in table.listed(pattern, "elements") {
        if table.child(element, "dotDotDotToken").is_some() {
            reads.all = true;
        }
        let name = table
            .child(element, "propertyName")
            .or_else(|| table.child(element, "name"));
        reads.add(name.and_then(|name| literal_key_name(table, name)));
    }
}

/// `cloneElement(child, { ...child.props })`, which gives the element its own props again.
fn is_given_back(table: &NodeTable, start: u32, spread: u32) -> bool {
    if table.kind(start) != K::PROPERTY_ACCESS_EXPRESSION {
        return false;
    }
    let call = table.parent(spread).and_then(|literal| table.parent(literal));
    call.filter(|call| table.kind(*call) == K::CALL_EXPRESSION)
        .and_then(|call| table.child(call, "expression"))
        .and_then(|callee| callee_name(table, callee))
        .is_some_and(|name| name == "cloneElement")
}

/// Every use of the variable a declaration names, in the function around it.
pub fn uses_of(table: &NodeTable, declaration: u32, name: u32) -> Vec<u32> {
    let function = std::iter::successors(table.parent(declaration), |node| table.parent(*node)).find(|node| {
        matches!(
            table.kind(*node),
            K::ARROW_FUNCTION | K::FUNCTION_EXPRESSION | K::FUNCTION_DECLARATION | K::METHOD_DECLARATION
        )
    });
    let Some(function) = function else { return vec![name] };
    let written = text(table, name);
    let mut uses = below(table, function);
    uses.retain(|node| *node != name && is_named(table, *node, &written) && !is_member_name(table, *node));
    uses
}

/// What the code around `start`, an expression that holds props, reads from it, also through variables that hold it.
pub fn object_reads(table: &NodeTable, start: u32) -> Reads {
    reads_from(table, start, vec![start])
}

pub fn reads_from(table: &NodeTable, start: u32, mut pending: Vec<u32>) -> Reads {
    let mut reads = Reads::default();
    let mut followed = HashSet::new();
    while let Some(object) = pending.pop() {
        if reads.all {
            break;
        }
        let gives_back = |spread: u32| is_given_back(table, start, spread);
        if let Some((declaration, name)) = place_reads(table, object, gives_back, &mut reads) {
            if followed.len() >= FOLLOWED {
                reads.all = true;
            } else if followed.insert(name) {
                pending.extend(uses_of(table, declaration, name));
            }
        }
    }
    reads
}

/// Adds what the place of `object` reads from it, or gives the variable declared to hold it.
fn place_reads(
    table: &NodeTable,
    mut object: u32,
    gives_back: impl Fn(u32) -> bool,
    reads: &mut Reads,
) -> Option<(u32, u32)> {
    while let Some(parent) = table
        .parent(object)
        .filter(|parent| unwrap_expression(table, *parent) != *parent)
    {
        object = parent;
    }
    let Some(parent) = table.parent(object) else {
        reads.all = true;
        return None;
    };
    let holds = |property: &str| table.child(parent, property) == Some(object);
    match table.kind(parent) {
        K::PROPERTY_ACCESS_EXPRESSION if holds("expression") => {
            reads.add(table.child(parent, "name").map(|name| text(table, name)))
        }
        K::ELEMENT_ACCESS_EXPRESSION if holds("expression") => {
            let key = table
                .child(parent, "argumentExpression")
                .map(|key| unwrap_expression(table, key));
            reads.add(key.and_then(|key| literal_key_name(table, key).filter(|_| table.kind(key) != K::IDENTIFIER)));
        }
        K::VARIABLE_DECLARATION if holds("initializer") => match table.child(parent, "name") {
            Some(pattern) if table.kind(pattern) == K::OBJECT_BINDING_PATTERN => pattern_reads(table, pattern, reads),
            Some(name) if table.kind(name) == K::IDENTIFIER => return Some((parent, name)),
            _ => reads.all = true,
        },
        K::SPREAD_ASSIGNMENT if gives_back(parent) => {}
        _ => reads.all = true,
    }
    None
}

/// Whether an identifier only names a member or a key, not the variable of the same name.
pub fn is_member_name(table: &NodeTable, identifier: u32) -> bool {
    let Some(parent) = table.parent(identifier) else {
        return false;
    };
    let named = |property: &str| table.child(parent, property) == Some(identifier);
    match table.kind(parent) {
        K::PROPERTY_ACCESS_EXPRESSION | K::PROPERTY_ASSIGNMENT | K::PROPERTY_SIGNATURE | K::JSX_ATTRIBUTE => {
            named("name")
        }
        K::BINDING_ELEMENT => named("propertyName"),
        K::QUALIFIED_NAME => named("right"),
        _ => false,
    }
}

fn gives_nothing(table: &NodeTable, statement: u32) -> bool {
    match table.kind(statement) {
        K::THROW_STATEMENT => true,
        K::RETURN_STATEMENT => table
            .child(statement, "expression")
            .is_none_or(|value| is_nothing(table, value)),
        _ => false,
    }
}

fn is_nothing(table: &NodeTable, expression: u32) -> bool {
    let value = unwrap_expression(table, expression);
    table.kind(value) == K::NULL_KEYWORD || is_named(table, value, "undefined")
}

/// A body that renders nothing: a placeholder, or a marker that its parent reads.
fn renders_nothing(table: &NodeTable, function: u32) -> bool {
    let Some(body) = table.child(function, "body") else {
        return true;
    };
    match table.kind(body) {
        K::BLOCK => table
            .listed(body, "statements")
            .iter()
            .all(|statement| gives_nothing(table, *statement)),
        _ => is_nothing(table, body),
    }
}

/// `memo(Part, areEqual)`: the comparison decides on props that the component need not read itself.
pub fn is_compared(table: &NodeTable, wrapped: u32) -> bool {
    std::iter::successors(table.parent(wrapped), |node| table.parent(*node))
        .take_while(|node| is_wrapper_call(table, *node) || unwrap_expression(table, *node) != *node)
        .any(|node| is_wrapper_call(table, node) && table.listed(node, "arguments").len() > 1)
}

/// The props that the function reads from its first parameter.
pub fn props_read(table: &NodeTable, function: u32) -> Reads {
    if renders_nothing(table, function) || is_compared(table, function) {
        return Reads::everything();
    }
    let parameter = table
        .listed(function, "parameters")
        .first()
        .and_then(|first| table.child(*first, "name"));
    let mut reads = Reads::default();
    let nodes = below(table, function);
    if table.kind(function) != K::ARROW_FUNCTION && nodes.iter().any(|node| is_named(table, *node, "arguments")) {
        return Reads::everything();
    }
    match parameter {
        Some(pattern) if table.kind(pattern) == K::OBJECT_BINDING_PATTERN => pattern_reads(table, pattern, &mut reads),
        Some(props) if table.kind(props) == K::IDENTIFIER => {
            let name = text(table, props);
            for node in nodes
                .into_iter()
                .filter(|node| *node != props && is_named(table, *node, &name) && !is_member_name(table, *node))
            {
                let found = object_reads(table, node);
                reads.all |= found.all;
                reads.include(found);
            }
        }
        _ => reads.all = true,
    }
    reads
}

/// Adds what the code of a file reads of the elements it is given.
pub fn note_element_reads(analysis: &mut Analysis, table: &NodeTable, nodes: &[u32]) {
    for node in nodes.iter().copied() {
        if let Some(reads) = element_reads(table, node) {
            analysis.registry.outside.elements.note(table, node, reads);
        }
    }
}

/// Adds the targets whose type a file takes, among the names that `may_be_target` lets through.
pub fn note_typed_targets(
    analysis: &mut Analysis,
    path: &str,
    table: &NodeTable,
    may_be_target: impl Fn(u32) -> bool,
) -> Result<(), String> {
    let nodes = (ROOT..table.count()).filter(|node| !in_documentation(table, *node));
    let named: Vec<u32> = nodes
        .filter_map(|node| match table.kind(node) {
            K::TYPE_QUERY => table.child(node, "exprName"),
            K::IMPORT_TYPE => table.child(node, "qualifier"),
            _ => None,
        })
        .filter(|name| may_be_target(*name))
        .filter_map(|name| {
            if table.kind(name) == K::QUALIFIED_NAME {
                table.child(name, "right")
            } else {
                Some(name)
            }
        })
        .collect();
    symbols_ahead(analysis, path, table, &named);
    for name in named {
        let symbol = referenced_symbol(analysis, path, table, name)?;
        let target = target_of_symbol(analysis, symbol.as_deref());
        analysis.registry.outside.typed.extend(target);
    }
    Ok(())
}

/// Keeps a member unread only when nothing outside its component reads it either.
pub fn settle(analysis: &mut Analysis) {
    let registry = &mut analysis.registry;
    let known: HashSet<String> = registry.targets.iter().map(|target| target.name.clone()).collect();
    let mut read_elsewhere: HashMap<String, bool> = HashMap::new();
    for (index, target) in registry.targets.iter_mut().enumerate() {
        for member in &mut target.members {
            member.unread &= !registry.outside.typed.contains(&index)
                && !registry.outside.elements.may_read(index, &member.name, &known);
            *read_elsewhere.entry(member.declaration.clone()).or_default() |= !member.unread;
        }
    }
    for member in registry.targets.iter_mut().flat_map(|target| &mut target.members) {
        member.unread &= !read_elsewhere[&member.declaration];
    }
}
