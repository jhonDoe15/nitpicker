//! The places where a component hands a child a value from its own state and later swaps it.
pub mod picks;
mod rows;
pub mod shown;
pub mod states;
pub mod swaps;

use super::child::forms::attribute;
use super::child::{Child, Kind, Known, Reading, is_cover};
use super::mount::{self, Keys, Mount};
use super::said::Stale;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Expression, FunctionBody, JSXAttribute, JSXAttributeItem, JSXAttributeValue, JSXElementName, JSXOpeningElement,
    Statement,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use shown::{Shown, Signature};
use states::{Followed, States};
use std::rc::Rc;
use swaps::Site;

struct Reader<'s, 'n, 'b> {
    module: Module<'b, 'b>,
    states: &'s States<'n, 'b>,
    component: NodeId,
    body: Span,
    statements: &'b [Statement<'b>],
}

/// A prop, its value and the state that the value follows.
type Passed<'b> = (&'b str, &'b Expression<'b>, Followed);

struct Element<'c, 'b> {
    id: NodeId,
    element: &'b JSXOpeningElement<'b>,
    child: &'c Rc<Child>,
    name: &'c str,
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

    fn props(&self, element: &'b JSXOpeningElement<'b>) -> Vec<Passed<'b>> {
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

    fn element(&self, id: NodeId, element: &'b JSXOpeningElement<'b>, known: &mut Known) -> Option<Stale> {
        let JSXElementName::IdentifierReference(name) = &element.name else {
            return None;
        };
        let props = self.props(element);
        if props.is_empty() || attribute(element, "ref").is_some() {
            return None;
        }
        let mut reading = Reading {
            module: self.module,
            known,
            depth: 0,
        };
        let child = reading.child(&name.name);
        if child.copies.is_empty() {
            return None;
        }
        let shown = Element {
            id,
            element,
            child: &child,
            name: &name.name,
        };
        props.into_iter().find_map(|prop| self.kept(&shown, prop))
    }

    fn kept(&self, shown: &Element<'_, 'b>, (prop, value, followed): Passed<'b>) -> Option<Stale> {
        let &Element {
            id,
            element,
            child,
            name,
        } = shown;
        let copies: Vec<_> = child.copies.iter().filter(|copy| copy.prop == prop).collect();
        let first = *copies.first()?;
        let keys = Keys {
            picked: Some(followed.state.value),
            covering: child.covers,
        };
        let nodes = self.states.nodes;
        if keys.renews(nodes, element) {
            return None;
        }
        let Mount { anchor, covers, keeper } = mount::survives(self.module, nodes, id, self.component, &keys)?;
        let key = element.attributes.iter().find_map(|item| match item {
            JSXAttributeItem::Attribute(found) if found.name.get_identifier().name == "key" => {
                Some(self.text(found.span))
            }
            _ => None,
        });
        let same: Signature = (self.text(element.name.span()), key);
        let site = Site {
            module: self.module,
            states: self.states,
            component: self.component,
            followed,
            body: self.body,
            statements: self.statements,
            element: nodes.semantic.nodes().parent_kind(id).span(),
            shown: Shown::of(self.states, anchor, self.body, self.statements, Some(same)),
            covers: child.covers || covers || is_cover(name),
        };
        let picked = site.swapped()?;
        let labels = copies
            .iter()
            .filter(|copy| copy.kind == first.kind)
            .map(|copy| copy.label.clone());
        Some(Stale {
            at: element.span,
            child: name.to_string(),
            prop: prop.to_string(),
            value: self.text(value.span()).split_whitespace().collect::<Vec<_>>().join(" "),
            setter: nodes.semantic.scoping().symbol_name(followed.state.setter).to_string(),
            kind: first.kind,
            through: first.through.clone(),
            copies: if first.kind == Kind::State {
                labels.collect()
            } else {
                vec![first.label.clone()]
            },
            subject: format!("{name}.{prop}"),
            empty: self.states.starts_empty(followed.state),
            field: picked.field,
            keeper,
            key: key.map(str::to_string),
            own_form: false,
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
    let mut found: Vec<Stale> = elements.collect();
    found.extend(super::own::read(module, &states, component, body));
    found
}
