mod dropped;
mod guard;
mod or;
mod refused;
mod usage;

use super::Context;
use super::field::built::UNREAD;
use super::field::shapes::{Decl, Shape};
use super::field::{Empty, Use, empty, names};
use super::origin::{Origin, Sent, path};
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::BTreeMap;

pub use guard::emptied;
pub use usage::zero_refused;

pub type Rows = BTreeMap<u32, String>;

pub struct Value<'b> {
    pub expression: &'b Expression<'b>,
    pub name: &'b str,
    pub origin: Origin,
}

impl<'b> Context<'_, 'b> {
    pub fn text(&self, expression: &Expression) -> &'b str {
        self.nodes.text(expression.span())
    }

    fn is_used_as_text(&self, expression: &Expression) -> bool {
        let written = self.text(expression);
        let signs = [
            format!("].includes({written})"),
            format!("String({written}).to"),
            format!("{written}.trim("),
            format!("{written} === '"),
            format!("{written} === \""),
        ];
        let source = self.nodes.semantic.source_text();
        signs.iter().any(|sign| source.contains(sign.as_str()))
            || ["toUpperCase", "toLowerCase"]
                .iter()
                .any(|call| source.contains(&format!("{written}.{call}(")))
    }

    fn is_used_as_list(&self, value: &Value) -> bool {
        let source = self.nodes.semantic.source_text();
        let written = self.text(value.expression);
        ["push", "map", "forEach", "filter"].iter().any(|call| {
            source.contains(&format!(".{}.{call}(", value.name)) || source.contains(&format!("{written}.{call}("))
        })
    }

    pub fn value(&self, expression: &'b Expression<'b>) -> Option<Value<'b>> {
        let (root, steps) = path(expression)?;
        let name = steps.last().copied().unwrap_or(root.name.as_str());
        let origin = self.origins.of_value(&self.fields, expression)?;
        if origin.sent == Sent::Argument && !self.is_stored_from(expression.span().start) {
            return None;
        }
        Some(Value {
            expression,
            name,
            origin,
        })
    }

    pub fn empty(&self, value: &Value, field: &str, target: Option<&Shape>, usage: Use) -> Option<Empty> {
        let declared: Vec<Decl> = [
            value.origin.shape.as_ref().and_then(|shape| shape.get(value.name)),
            target.and_then(|shape| shape.get(field)),
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
        let empty = empty(field, &declared, usage, || self.is_shown_as_zero(&[field, value.name]))?;
        let shapes = [value.origin.shape.as_ref(), target];
        let unread = shapes.into_iter().flatten().any(|shape| shape.contains_key(UNREAD));
        if unread && declared.is_empty() {
            return None;
        }
        if empty != Empty::Text && self.is_used_as_a_string(value) {
            return None;
        }
        if empty == Empty::Text && self.is_used_as_list(value) {
            return None;
        }
        if empty == Empty::Zero
            && !declared.iter().any(|decl| decl.allows_zero)
            && (names::is_never_zero(value.name)
                || self.is_used_as_text(value.expression)
                || self.is_refused_before(value)
                || declared.is_empty() && self.is_a_role(field))
        {
            return None;
        }
        let as_text = matches!(value.origin.sent, Sent::Address | Sent::Form) && empty != Empty::Text;
        (!as_text).then_some(empty)
    }
}

pub fn all(context: &Context) -> Rows {
    let mut rows = Rows::new();
    for node in context.nodes.semantic.nodes().iter() {
        match node.kind() {
            AstKind::IfStatement(found) => {
                guard::statement(context, &mut rows, found);
                refused::statement(context, &mut rows, found);
            }
            AstKind::SpreadElement(spread) => guard::spread(context, &mut rows, node.id(), spread),
            AstKind::LogicalExpression(_) | AstKind::ConditionalExpression(_) => {
                or::expression(context, &mut rows, node.id(), node.kind());
            }
            AstKind::CallExpression(call) => dropped::call(context, &mut rows, node.id(), call),
            _ => {}
        }
    }
    rows
}
