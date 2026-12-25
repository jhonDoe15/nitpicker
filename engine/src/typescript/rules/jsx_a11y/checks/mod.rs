//! The rules by the node they visit: an attribute, an opening element, or a whole element.
mod aria;
mod content;
mod forms;
mod interactions;
mod tabbing;

use super::Run;
use super::data::tables;
use super::props::element_type;
use super::props::value::Unsure;
use crate::typescript::rules::support::view::Node;

/// An opening element, its type as `elementType` gives it, and its attributes.
pub struct Tag<'v> {
    pub node: Node<'v>,
    kind: Result<String, Unsure>,
    pub attributes: Vec<Node<'v>>,
}

impl<'v> Tag<'v> {
    pub fn of(node: Node<'v>) -> Tag<'v> {
        Tag {
            node,
            kind: element_type(node),
            attributes: node.nodes("attributes"),
        }
    }

    pub fn kind(&self) -> Result<&str, Unsure> {
        self.kind.as_deref().map_err(|unsure| *unsure)
    }

    /// Whether the type is a DOM element of aria-query.
    pub fn is_dom(&self) -> Result<bool, Unsure> {
        Ok(tables().dom.contains_key(self.kind()?))
    }
}

pub fn attribute(run: &mut Run, node: Node) {
    let Some(parent) = node.parent().filter(|parent| parent.is("JSXOpeningElement")) else {
        return;
    };
    let tag = Tag::of(parent);
    aria::attribute(run, node, &tag);
    tabbing::attribute(run, node, &tag);
    interactions::attribute(run, node, &tag);
}

pub fn opening(run: &mut Run, node: Node) {
    let tag = Tag::of(node);
    aria::opening(run, &tag);
    content::opening(run, &tag);
    forms::opening(run, &tag);
    interactions::opening(run, &tag);
    tabbing::opening(run, &tag);
}

pub fn element(run: &mut Run, node: Node) {
    let Some(opening) = node.node("openingElement") else {
        return;
    };
    let tag = Tag::of(opening);
    content::element(run, node, &tag);
    forms::element(run, node, &tag);
}
