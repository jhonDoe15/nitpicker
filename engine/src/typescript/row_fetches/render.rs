//! What a component renders: the elements a row brings with it, and the lists that make rows.
use super::find::{Body, Callable, Module, resolve};
use super::value::{Bound, Env, Value, eval};
use super::walk::{Frame, Hit, Site, Walk, bind_parameters};
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, CallExpression, ChainElement, Expression, JSXAttributeItem,
    JSXAttributeValue, JSXChild, JSXElement, JSXElementName, JSXExpressionContainer, LogicalOperator,
};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

const LISTS: [&str; 2] = ["map", "flatMap"];
/// A list cut to this many entries or fewer is not worth a bulk request.
const FEW: f64 = 5.0;
/// Words in the names of wrappers that may not render what they are given until later.
const DEFERRED: [&str; 29] = [
    "modal",
    "dialog",
    "drawer",
    "popover",
    "tooltip",
    "hover",
    "dropdown",
    "menu",
    "collapse",
    "collapsible",
    "collapsed",
    "accordion",
    "tab",
    "tabs",
    "lazy",
    "expand",
    "expandable",
    "disclosure",
    "sheet",
    "overlay",
    "popup",
    "popper",
    "when",
    "gate",
    "guard",
    "select",
    "transition",
    "activity",
    "if",
];
/// Words that hide what they wrap only when they name the wrapper itself, as `Feature` does and `FeatureCard` not.
const DEFERRED_LAST: [&str; 5] = ["details", "detail", "feature", "access", "permission"];
const PASSED_ON: [&str; 2] = ["{children}", "{props.children}"];

fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for character in name.chars() {
        if character == '.' || character.is_ascii_uppercase() {
            words.push(String::new());
        }
        if character != '.'
            && let Some(word) = words.last_mut()
        {
            word.push(character.to_ascii_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

pub fn deferred(name: &str) -> bool {
    let words = words(name);
    let last = words.last().is_some_and(|word| DEFERRED_LAST.contains(&word.as_str()));
    last || words.iter().any(|word| DEFERRED.contains(&word.as_str())) || matches!(name, "Show" | "Switch")
}

fn passes_on(frame: &Frame, name: &str) -> bool {
    let mut answer = true;
    resolve(frame.module, name, &mut |found, callable| {
        let span = match callable.body {
            Body::Block(body) => body.span,
            Body::Expression(expression) => expression.span(),
        };
        let written = span.source_text(found.text);
        answer = if written.contains("children") {
            PASSED_ON.iter().any(|sign| written.contains(sign))
        } else {
            written.contains("{...")
        };
    });
    answer
}

/// An array literal is a list written in the code, whatever its entries are worked out from.
pub fn written(array: &ArrayExpression) -> bool {
    !array
        .elements
        .iter()
        .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)))
}

fn number(module: Module, expression: &Expression) -> Option<f64> {
    match expression.get_inner_expression() {
        Expression::NumericLiteral(literal) => Some(literal.value),
        Expression::Identifier(name) => module.constant(&name.name),
        _ => None,
    }
}

fn chained<'b, 'a>(expression: &'b Expression<'a>) -> Option<&'b CallExpression<'a>> {
    match expression.get_inner_expression() {
        Expression::CallExpression(call) => Some(call),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => Some(call),
            _ => None,
        },
        _ => None,
    }
}

pub fn few(module: Module, list: &Expression) -> bool {
    let Some(call) = chained(list) else { return false };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    let end = call.arguments.get(1).and_then(Argument::as_expression);
    let short = end
        .and_then(|end| number(module, end))
        .is_some_and(|end| end > 0.0 && end <= FEW);
    member.property.name == "slice" && short || few(module, &member.object)
}

impl Walk {
    pub fn expression(&mut self, frame: &mut Frame, expression: &Expression) {
        match expression.get_inner_expression() {
            Expression::JSXElement(element) => self.element(frame, element),
            Expression::JSXFragment(fragment) => self.children(frame, &fragment.children),
            Expression::CallExpression(call) => self.call(frame, call),
            Expression::ChainExpression(chain) => {
                if let ChainElement::CallExpression(call) = &chain.expression {
                    self.call(frame, call);
                }
            }
            Expression::ConditionalExpression(choice) => {
                if !(frame.row && eval(&frame.env, &choice.test).other) {
                    self.expression(frame, &choice.consequent);
                    self.expression(frame, &choice.alternate);
                }
            }
            Expression::LogicalExpression(logical) => {
                let outside = eval(&frame.env, &logical.left).other;
                if !(frame.row && outside && logical.operator == LogicalOperator::And) {
                    self.expression(frame, &logical.left);
                }
                if !(frame.row && outside) {
                    self.expression(frame, &logical.right);
                }
            }
            Expression::ArrayExpression(array) => {
                for element in array.elements.iter().filter_map(|each| each.as_expression()) {
                    self.expression(frame, element);
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, frame: &mut Frame, call: &CallExpression) {
        if self.hook(frame, call).is_some() {
            return;
        }
        let callback = call.arguments.last().and_then(Argument::as_expression);
        let callback = callback.and_then(|callback| match callback {
            Expression::ArrowFunctionExpression(arrow) => {
                let body = match arrow.get_expression() {
                    Some(expression) => Body::Expression(expression),
                    None => Body::Block(arrow.get_function_body()?),
                };
                Some(Callable {
                    params: &arrow.params,
                    body,
                })
            }
            _ => None,
        });
        if let Expression::Identifier(callee) = &call.callee {
            if let Some(callback) = callback.filter(|_| callee.name == "useMemo") {
                self.body(frame, callback.body);
            }
            return;
        }
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        self.expression(frame, &member.object);
        let Some(callback) = callback else { return };
        if LISTS.contains(&member.property.name.as_str()) {
            self.list(frame, &member.object, callback);
        }
    }

    /// One row of the list: the callback read with its first parameter holding an entry.
    fn list(&mut self, frame: &mut Frame, list: &Expression, callback: Callable) {
        let value = eval(&frame.env, list);
        let inline = matches!(list.get_inner_expression(), Expression::ArrayExpression(array) if written(array));
        let runtime = frame.row || value.other || value.data || value.item.is_some();
        if inline || value.short || few(frame.module, list) || !runtime {
            return;
        }
        let name = list.span().source_text(frame.module.text).to_string();
        let entry = callback
            .params
            .items
            .first()
            .and_then(|first| first.pattern.get_binding_identifier());
        let path = entry.map_or_else(|| "item".to_string(), |entry| entry.name.to_string());
        let mut env: Env = frame.env.clone();
        let runtime = value.other || value.data || value.item.is_some();
        let item = if runtime { Value::item(&path) } else { Value::other() };
        bind_parameters(&mut env, callback, &[Bound::One(item)]);
        if frame.row {
            let outer = std::mem::replace(&mut frame.env, env);
            self.body(frame, callback.body);
            frame.env = outer;
            return;
        }
        let mut row = Frame::new(frame.module, frame.owner, env, true);
        self.body(&mut row, callback.body);
        if frame.module.path != self.root {
            return;
        }
        if let Some(hit) = row.hit.filter(|hit| hit.sent && !hit.row.is_empty()) {
            self.sites.push(Site { list: name, hit });
        }
    }

    fn attributes(&mut self, frame: &mut Frame, element: &JSXElement) -> Bound {
        let mut fields = BTreeMap::new();
        let mut rest = Value::default();
        for attribute in &element.opening_element.attributes {
            match attribute {
                JSXAttributeItem::SpreadAttribute(spread) => {
                    let value = eval(&frame.env, &spread.argument);
                    rest.item = rest.item.or(value.item);
                    rest.other = rest.other || value.other;
                }
                JSXAttributeItem::Attribute(attribute) => {
                    let value = match &attribute.value {
                        Some(JSXAttributeValue::ExpressionContainer(container)) => {
                            container.expression.as_expression().map(|each| eval(&frame.env, each))
                        }
                        _ => None,
                    };
                    let name = attribute.name.span().source_text(frame.module.text).to_string();
                    fields.insert(name, value.unwrap_or_default());
                }
            }
        }
        Bound::Record(fields, rest)
    }

    fn element(&mut self, frame: &mut Frame, element: &JSXElement) {
        let name = &element.opening_element.name;
        let written = name.span().source_text(frame.module.text);
        if !frame.row {
            for attribute in &element.opening_element.attributes {
                if let JSXAttributeItem::Attribute(attribute) = attribute
                    && let Some(JSXAttributeValue::ExpressionContainer(container)) = &attribute.value
                {
                    self.container(frame, container);
                }
            }
            return self.children(frame, &element.children);
        }
        let component = match name {
            JSXElementName::IdentifierReference(identifier) => Some(identifier.name.as_str()),
            JSXElementName::MemberExpression(_) => None,
            _ => return self.children(frame, &element.children),
        };
        if frame.guarded || !element.children.is_empty() && deferred(written) {
            return;
        }
        if let Some(component) = component {
            let props = self.attributes(frame, element);
            let (hit, _) = self.function(frame.module, component, &[props], true);
            let at = element.span.start;
            frame.found(hit.map(|hit| Hit {
                row: component.to_string(),
                at,
                ..hit
            }));
            if frame.hit.as_ref().is_some_and(|hit| hit.at == at) || !passes_on(frame, component) {
                return;
            }
        }
        self.children(frame, &element.children);
    }

    fn container(&mut self, frame: &mut Frame, container: &JSXExpressionContainer) {
        if let Some(expression) = container.expression.as_expression() {
            self.expression(frame, expression);
        }
    }

    fn children(&mut self, frame: &mut Frame, children: &[JSXChild]) {
        for child in children {
            match child {
                JSXChild::Element(element) => self.element(frame, element),
                JSXChild::Fragment(fragment) => self.children(frame, &fragment.children),
                JSXChild::ExpressionContainer(container) => self.container(frame, container),
                _ => {}
            }
        }
    }
}
