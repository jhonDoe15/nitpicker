//! Whether an element is made again when a component shows another value, by its keys and what is around it.
use super::child::forms::{attribute, root_name, value_of};
use super::child::is_cover;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::row_fetches::render::deferred;
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, JSXAttributeItem, JSXAttributeValue, JSXOpeningElement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

/// Words of wrappers that show one of the things in them at a time.
const SWITCHES: [&str; 10] = [
    "route", "routes", "router", "step", "steps", "stepper", "carousel", "swiper", "slide", "switch",
];
/// Attributes of a wrapper that shows what is in it only at times.
const OPENS: [&str; 7] = ["open", "show", "isOpen", "visible", "opened", "active", "in"];
/// Options of Ant Design's covers that drop their content.
const DROPS: [&str; 2] = ["destroyOnHidden", "destroyOnClose"];

/// What the keys around an element are judged against.
#[derive(Default)]
pub struct Keys {
    /// The state that another record is set into.
    pub picked: Option<SymbolId>,
    /// The element lies over the page, so it is closed before the next pick.
    pub covering: bool,
}

pub struct Mount {
    /// What shows the element: itself, or a modal around it that keeps its content while closed.
    pub anchor: NodeId,
    pub covers: bool,
    /// The modal or drawer that keeps its content, by its tag.
    pub keeper: Option<String>,
}

fn is_off(element: &JSXOpeningElement, name: &str) -> bool {
    attribute(element, name)
        .and_then(value_of)
        .is_some_and(|value| matches!(value, Expression::BooleanLiteral(flag) if !flag.value))
}

fn is_on(element: &JSXOpeningElement, name: &str) -> bool {
    attribute(element, name).is_some() && !is_off(element, name)
}

fn constant(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        _ => false,
    }
}

impl Keys {
    fn is_picked(&self, nodes: &Nodes, test: &Expression) -> bool {
        match test.get_inner_expression() {
            Expression::Identifier(name) => self.picked.is_some() && nodes.symbol(name) == self.picked,
            Expression::UnaryExpression(not) => self.is_picked(nodes, &not.argument),
            _ => false,
        }
    }

    /// The key is the same for any two records.
    fn never_changes(&self, nodes: &Nodes, value: Option<&JSXAttributeValue>) -> bool {
        let Some(value) = value else {
            return false;
        };
        let expression = match value {
            JSXAttributeValue::StringLiteral(_) => return true,
            JSXAttributeValue::ExpressionContainer(container) => container.expression.as_expression(),
            _ => None,
        };
        let expression = expression.map(|expression| match expression.get_inner_expression() {
            Expression::Identifier(name) => nodes.initializer(name).unwrap_or(expression),
            _ => expression,
        });
        expression.is_some_and(|expression| match expression.get_inner_expression() {
            Expression::ConditionalExpression(choice) => {
                !self.covering
                    && self.is_picked(nodes, &choice.test)
                    && constant(&choice.consequent)
                    && constant(&choice.alternate)
            }
            other => constant(other),
        })
    }

    /// The element has a key that makes it again for another record.
    pub fn renews(&self, nodes: &Nodes, element: &JSXOpeningElement) -> bool {
        element.attributes.iter().any(|item| match item {
            JSXAttributeItem::Attribute(found) => {
                found.name.get_identifier().name == "key" && !self.never_changes(nodes, found.value.as_ref())
            }
            JSXAttributeItem::SpreadAttribute(spread) => nodes.text(spread.span).contains("key"),
        })
    }
}

/// The element may unmount what is in it.
fn may_unmount(nodes: &Nodes, element: &JSXOpeningElement) -> bool {
    let tag = nodes.text(element.name.span());
    let switches = words(tag).iter().any(|word| SWITCHES.contains(&word.as_str()));
    let opens = OPENS.iter().any(|name| attribute(element, name).is_some());
    deferred(tag) || is_cover(tag) || switches || opens
}

/// `Modal` or `Drawer` of Ant Design.
fn ant_cover<'b>(module: Module<'b, '_>, element: &JSXOpeningElement) -> Option<&'b str> {
    let (source, exported) = module.import(root_name(&element.name)?)?;
    (source == "antd" && matches!(exported, "Modal" | "Drawer")).then_some(exported)
}

/// Where the element is shown from, when nothing around it renews it.
pub fn survives(module: Module, nodes: &Nodes, id: NodeId, component: NodeId, keys: &Keys) -> Option<Mount> {
    let all = nodes.semantic.nodes();
    let mut mount = Mount {
        anchor: all.parent_id(id),
        covers: false,
        keeper: None,
    };
    let mut forced = false;
    for above in all.ancestor_ids(id).skip(1) {
        match all.kind(above) {
            AstKind::JSXElement(outer) => {
                let element = &outer.opening_element;
                let tag = nodes.text(element.name.span());
                if keys.renews(nodes, element) {
                    return None;
                }
                if let Some(ant) = ant_cover(module, element) {
                    if DROPS.iter().any(|name| is_on(element, name)) {
                        return None;
                    }
                    mount.covers = true;
                    mount.keeper = Some(tag.to_string());
                    if ant == "Modal" {
                        mount.anchor = above;
                    }
                } else if is_on(element, "keepMounted") || tag == "dialog" {
                    mount.covers = true;
                    mount.keeper = Some(tag.to_string());
                } else if is_on(element, "forceMount") {
                    forced = true;
                } else if forced && !words(tag).iter().any(|word| word == "portal") {
                    mount.covers |= is_cover(tag);
                } else if may_unmount(nodes, element) {
                    return None;
                }
            }
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                return (above == component).then_some(mount);
            }
            _ => {}
        }
    }
    None
}
