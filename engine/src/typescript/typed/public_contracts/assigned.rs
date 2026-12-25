//! `({ name } = value)`: members read by a destructuring assignment. The compiler gives such a pattern the type of what
//! it writes to, so the type read is reached from the value's own type instead.
use crate::typescript::tree::Tree;
use crate::typescript::types::server::Type;
use crate::typescript::types::session::Session;
use crate::typescript::types::tables::type_flags;
use oxc_ast::AstKind;
use oxc_ast::ast::{ObjectAssignmentTarget, PropertyKey};
use oxc_span::{GetSpan, Span};
use serde::Deserialize;
use serde_json::json;

/// How a nested pattern is reached from the value that is taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Property(String),
    /// An element of the value: the one at an index, or any one, as `for...of` takes it.
    Element(Option<usize>),
}

/// The name a key spells out: `name`, `'name'` or `['name']`.
pub fn written_name(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

fn index_in(targets: &[Option<impl GetSpan>], at: Span) -> Option<usize> {
    targets
        .iter()
        .position(|target| target.as_ref().is_some_and(|target| target.span() == at))
}

/// The expression a pattern's value comes from and the steps from that expression to the pattern.
pub fn source_of(tree: &Tree, pattern: u32) -> Option<(Span, Vec<Step>)> {
    let mut steps = Vec::new();
    let mut child = pattern;
    loop {
        let at = tree.kind(child).span();
        let parent = tree.parent(child)?;
        let source = match tree.kind(parent) {
            AstKind::AssignmentTargetPropertyProperty(property) => {
                steps.push(Step::Property(written_name(&property.name)?));
                None
            }
            AstKind::ArrayAssignmentTarget(array) => {
                steps.push(Step::Element(Some(index_in(&array.elements, at)?)));
                None
            }
            AstKind::AssignmentTargetWithDefault(_) | AstKind::ObjectAssignmentTarget(_) => None,
            AstKind::AssignmentExpression(assignment) if assignment.left.span() == at => Some(assignment.right.span()),
            AstKind::ForOfStatement(statement) if !statement.r#await && statement.left.span() == at => {
                steps.push(Step::Element(None));
                Some(statement.right.span())
            }
            _ => return None,
        };
        if let Some(source) = source {
            steps.reverse();
            return Some((source, steps));
        }
        child = parent;
    }
}

pub fn names_of(pattern: &ObjectAssignmentTarget) -> Vec<String> {
    use oxc_ast::ast::AssignmentTargetProperty as Property;
    let names = pattern.properties.iter().filter_map(|property| match property {
        Property::AssignmentTargetPropertyIdentifier(named) => Some(named.binding.name.to_string()),
        Property::AssignmentTargetPropertyProperty(named) => written_name(&named.name),
    });
    names.collect()
}

#[derive(Deserialize)]
struct IndexInfo {
    #[serde(rename = "keyType")]
    key: Type,
    #[serde(rename = "valueType", alias = "type")]
    value: Type,
}

fn property(session: &mut Session, holder: &Type, name: &str, location: &str) -> Result<Option<Type>, String> {
    let Some(symbol) = session.property_of(holder.id, name)? else {
        return Ok(None);
    };
    session.server.type_of_symbol_at(&session.project, symbol.id, location)
}

const LISTS: [&str; 9] = [
    "ArrayIterator",
    "Generator",
    "Iterable",
    "IterableIterator",
    "IteratorObject",
    "MapIterator",
    "ReadonlySet",
    "Set",
    "SetIterator",
];
const MAPS: [&str; 2] = ["Map", "ReadonlyMap"];

/// The type of what `for...of` takes from a collection of the standard library: the element at `index` when it is
/// an entry of a map, which has no type of its own to ask for.
fn iterated(session: &mut Session, holder: &Type, index: Option<usize>) -> Result<Option<Type>, String> {
    let symbol = session.symbol_of_type(holder)?;
    let name = symbol.map(|symbol| symbol.name.clone()).unwrap_or_default();
    let taken = if MAPS.contains(&name.as_str()) {
        index
    } else {
        LISTS.contains(&name.as_str()).then_some(0)
    };
    let Some(taken) = taken else { return Ok(None) };
    let arguments: Option<Vec<Type>> = session.ask("getTypeArguments", json!({ "type": holder.id }))?;
    Ok(arguments.unwrap_or_default().into_iter().nth(taken))
}

fn element(session: &mut Session, holder: &Type) -> Result<Option<Type>, String> {
    let infos: Option<Vec<IndexInfo>> = session.ask("getIndexInfosOfType", json!({ "type": holder.id }))?;
    let by_number = |info: &IndexInfo| info.key.flags & type_flags::NUMBER != 0;
    Ok(infos
        .unwrap_or_default()
        .into_iter()
        .find(by_number)
        .map(|info| info.value))
}

fn stepped(session: &mut Session, holder: &Type, step: &Step, location: &str) -> Result<Option<Type>, String> {
    match step {
        Step::Property(name) => property(session, holder, name, location),
        Step::Element(Some(index)) => match property(session, holder, &index.to_string(), location)? {
            Some(found) => Ok(Some(found)),
            None => element(session, holder),
        },
        Step::Element(None) => match element(session, holder)? {
            Some(found) => Ok(Some(found)),
            None => iterated(session, holder, None),
        },
    }
}

/// The type a pattern takes apart, from the type of the expression at `location`.
pub fn reached(session: &mut Session, whole: Type, steps: &[Step], location: &str) -> Result<Option<Type>, String> {
    let mut current = whole;
    let mut left = steps;
    while let [step, rest @ ..] = left {
        left = rest;
        let mut next = stepped(session, &current, step, location)?;
        if let (None, Step::Element(None), [Step::Element(Some(index)), after @ ..]) = (&next, step, rest) {
            next = iterated(session, &current, Some(*index))?;
            left = after;
        }
        let Some(next) = next else { return Ok(None) };
        let plain: Option<Type> = session.ask("getNonNullableType", json!({ "objectId": next.id }))?;
        let Some(plain) = plain else { return Ok(None) };
        current = plain;
    }
    Ok(Some(current))
}
