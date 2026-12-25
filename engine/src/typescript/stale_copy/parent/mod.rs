//! The places where a component hands a child a value from its own state and later swaps it.
mod picks;
mod shown;
mod states;
mod swaps;

use super::child::{Child, is_cover};
use crate::typescript::row_fetches::find::{Module, function_named};
use crate::typescript::row_fetches::render::deferred;
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Expression, FunctionBody, JSXAttribute, JSXAttributeItem, JSXAttributeValue, JSXElementName, JSXOpeningElement,
    Statement,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use shown::Shown;
use states::{Followed, States};
use std::collections::HashMap;
use std::rc::Rc;
use swaps::Site;

/// Words of wrappers that show one of the things in them at a time.
const SWITCHES: [&str; 10] = [
    "route", "routes", "router", "step", "steps", "stepper", "carousel", "swiper", "slide", "switch",
];
/// Attributes of a wrapper that shows what is in it only at times.
const OPENS: [&str; 7] = ["open", "show", "isOpen", "visible", "opened", "active", "in"];

/// The components read so far, by the name the file has for them.
pub type Known = HashMap<String, Rc<Child>>;

pub struct Stale {
    pub at: Span,
    pub child: String,
    pub prop: String,
    pub value: String,
    pub setter: String,
    /// The states of the child that hold the old value.
    pub copies: Vec<String>,
}

struct Reader<'s, 'n, 'b> {
    module: Module<'b, 'b>,
    states: &'s States<'n, 'b>,
    component: NodeId,
    body: Span,
    statements: &'b [Statement<'b>],
}

fn passed<'b>(attribute: &'b JSXAttribute<'b>) -> Option<&'b Expression<'b>> {
    match attribute.value.as_ref()? {
        JSXAttributeValue::ExpressionContainer(container) => container.expression.as_expression(),
        _ => None,
    }
}

impl<'b> Reader<'_, '_, 'b> {
    fn text(&self, span: Span) -> &'b str {
        span.source_text(self.module.text)
    }

    /// The element has one of these attributes.
    fn has(&self, element: &JSXOpeningElement, names: &[&str]) -> bool {
        element.attributes.iter().any(|attribute| match attribute {
            JSXAttributeItem::Attribute(attribute) => names.contains(&self.text(attribute.name.span())),
            JSXAttributeItem::SpreadAttribute(spread) => {
                names.contains(&"key") && self.text(spread.span).contains("key")
            }
        })
    }

    /// The element may unmount what is in it.
    fn may_unmount(&self, element: &JSXOpeningElement) -> bool {
        let tag = self.text(element.name.span());
        let switches = words(tag).iter().any(|word| SWITCHES.contains(&word.as_str()));
        deferred(tag) || is_cover(tag) || switches || self.has(element, &OPENS)
    }

    /// The child is one fixed place of the component, and nothing around it renews it.
    fn is_fixed(&self, id: NodeId) -> bool {
        let nodes = self.states.nodes.semantic.nodes();
        for above in nodes.ancestor_ids(id).skip(1) {
            match nodes.kind(above) {
                AstKind::JSXElement(outer) => {
                    let element = &outer.opening_element;
                    if self.has(element, &["key"]) || self.may_unmount(element) {
                        return false;
                    }
                }
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => return above == self.component,
                _ => {}
            }
        }
        false
    }

    fn props(&self, element: &'b JSXOpeningElement<'b>) -> Vec<(&'b str, &'b Expression<'b>, Followed)> {
        let attributes = element.attributes.iter().filter_map(|attribute| match attribute {
            JSXAttributeItem::Attribute(attribute) => Some(attribute),
            JSXAttributeItem::SpreadAttribute(_) => None,
        });
        attributes
            .filter_map(|attribute| {
                let value = passed(attribute)?;
                Some((self.text(attribute.name.span()), value, self.states.followed(value)?))
            })
            .collect()
    }

    fn child(&self, name: &str, known: &mut Known) -> Rc<Child> {
        let made = || {
            let mut child = Child::default();
            function_named(self.module, name, &mut |found, callable| {
                child = super::child::read(found, callable);
            });
            Rc::new(child)
        };
        known.entry(name.to_string()).or_insert_with(made).clone()
    }

    fn element(&self, id: NodeId, element: &'b JSXOpeningElement<'b>, known: &mut Known) -> Option<Stale> {
        let JSXElementName::IdentifierReference(name) = &element.name else {
            return None;
        };
        let props = self.props(element);
        if props.is_empty() || self.has(element, &["key", "ref"]) || !self.is_fixed(id) {
            return None;
        }
        let child = self.child(&name.name, known);
        if child.copies.is_empty() {
            return None;
        }
        let nodes = self.states.nodes.semantic.nodes();
        let whole = nodes.parent_id(id);
        props.into_iter().find_map(|(prop, value, followed)| {
            let copied = child.copies.iter().filter(|copy| copy.prop == prop);
            let copies: Vec<String> = copied.map(|copy| copy.state.clone()).collect();
            let site = Site {
                states: self.states,
                component: self.component,
                followed,
                body: self.body,
                statements: self.statements,
                element: nodes.kind(whole).span(),
                shown: Shown::of(self.states, whole, self.body, self.statements),
                covers: child.covers || is_cover(&name.name),
            };
            (!copies.is_empty() && site.is_swapped()).then(|| Stale {
                at: element.span,
                child: name.name.to_string(),
                prop: prop.to_string(),
                value: self.text(value.span()).split_whitespace().collect::<Vec<_>>().join(" "),
                setter: self
                    .states
                    .nodes
                    .semantic
                    .scoping()
                    .symbol_name(followed.state.setter)
                    .to_string(),
                copies,
            })
        })
    }
}

/// The children that a component of the file keeps while it swaps a value they got.
pub fn read<'b>(
    nodes: &Nodes<'b>,
    module: Module<'b, 'b>,
    body: &'b FunctionBody<'b>,
    known: &mut Known,
) -> Vec<Stale> {
    let states = States::of(nodes, &body.statements);
    let Some(component) = nodes.owner(body.span).filter(|_| !states.all.is_empty()) else {
        return Vec::new();
    };
    let reader = Reader {
        module,
        states: &states,
        component,
        body: body.span,
        statements: &body.statements,
    };
    let elements = nodes.within(body.span).filter_map(|(id, kind)| match kind {
        AstKind::JSXOpeningElement(element) => reader.element(id, element, known),
        _ => None,
    });
    elements.collect()
}
