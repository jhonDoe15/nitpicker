//! The assignments that `handleExpressionStatement` (`typescript/visitors/exports.ts`) reads as exports of a JavaScript
//! file: `exports.a = ..`, `module.exports.a = ..` and `module.exports = ..`, with the names they pass on from a
//! `require`.
use super::super::imports::{Phase, Site};
use super::{Collector, DEFAULT, How, Kind, STAR};
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentOperator, CallExpression, Expression, MemberExpression, ObjectExpression,
    ObjectPropertyKind, PropertyKey,
};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

struct Text {
    value: String,
    at: u32,
}

impl Collector<'_> {
    pub(super) fn commonjs_export(&mut self, expression: &Expression) {
        let Expression::AssignmentExpression(assignment) = expression else {
            return;
        };
        let member = assignment.left.as_member_expression();
        let Some(member) = member.filter(|_| assignment.operator == AssignmentOperator::Assign) else {
            return;
        };
        let object = member.object();
        let property = plain_name(member);
        if let Some(name) = property.as_ref().filter(|_| is_named(object, "exports")) {
            self.commonjs_name(name, false);
        } else if object.as_member_expression().is_some_and(is_module_exports) {
            if let Some(name) = property.or_else(|| computed_name(member)) {
                let passes_on = self.passes_on(&name.value, &assignment.right);
                self.commonjs_name(&name, passes_on);
            }
        } else if is_module_exports(member) {
            self.module_exports(assignment);
        }
    }

    fn commonjs_name(&mut self, name: &Text, passes_on: bool) {
        if !self.skip_exports {
            self.add_export(
                &name.value,
                Kind::Unknown,
                name.at,
                passes_on,
                BTreeSet::new(),
                Vec::new(),
            );
        }
    }

    /// `module.exports.name = require('x').member`.
    fn passes_on(&mut self, name: &str, right: &Expression) -> bool {
        let Some(read) = right.as_member_expression() else {
            return false;
        };
        let Expression::CallExpression(call) = read.object() else {
            return false;
        };
        let required = required(call).filter(|_| call.arguments.len() == 1);
        let member = plain_name(read).or_else(|| computed_name(read));
        let (Some(module), Some(member)) = (required, member) else {
            return false;
        };
        let alias = (name != member.value).then_some(name);
        let site = Site::new(module.at, false, Phase::Walk);
        self.add_import(&module.value, Some(&member.value), alias, None, How::ReExport, site);
        true
    }

    fn passes_all_on(&mut self, module: &Text) {
        let site = Site::new(module.at, false, Phase::Walk);
        self.add_import(&module.value, Some(STAR), None, None, How::ReExport, site);
    }

    fn module_exports(&mut self, assignment: &AssignmentExpression) {
        let default = Text {
            value: DEFAULT.to_string(),
            at: assignment.right.span().start,
        };
        match &assignment.right {
            Expression::ObjectExpression(object) if !self.skip_exports => self.exported_object(object, &default),
            Expression::ObjectExpression(_) => {}
            Expression::CallExpression(call) if is_named(&call.callee, "require") => {
                if let Some(module) = required(call) {
                    self.passes_all_on(&module);
                }
            }
            _ => self.commonjs_name(&default, false),
        }
    }

    /// An object of nothing but shorthand properties exports each of them, any other is the default export.
    fn exported_object(&mut self, object: &ObjectExpression, default: &Text) {
        let names: Option<Vec<Text>> = object.properties.iter().map(shorthand).collect();
        match names.filter(|names| !names.is_empty()) {
            Some(names) => names.iter().for_each(|name| self.commonjs_name(name, false)),
            None => self.commonjs_name(default, false),
        }
        for property in &object.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = property
                && let Expression::CallExpression(call) = &spread.argument
                && let Some(module) = required(call)
            {
                self.passes_all_on(&module);
            }
        }
    }
}

fn shorthand(property: &ObjectPropertyKind) -> Option<Text> {
    let ObjectPropertyKind::ObjectProperty(property) = property else {
        return None;
    };
    let PropertyKey::StaticIdentifier(key) = &property.key else {
        return None;
    };
    property.shorthand.then(|| Text {
        value: key.name.to_string(),
        at: key.span.start,
    })
}

fn is_named(expression: &Expression, name: &str) -> bool {
    matches!(expression, Expression::Identifier(found) if found.name == name)
}

fn is_module_exports(member: &MemberExpression) -> bool {
    is_named(member.object(), "module") && plain_name(member).is_some_and(|name| name.value == "exports")
}

/// The name behind the dot.
fn plain_name(member: &MemberExpression) -> Option<Text> {
    let MemberExpression::StaticMemberExpression(member) = member else {
        return None;
    };
    Some(Text {
        value: member.property.name.to_string(),
        at: member.property.span.start,
    })
}

/// The text between the brackets.
fn computed_name(member: &MemberExpression) -> Option<Text> {
    let MemberExpression::ComputedMemberExpression(member) = member else {
        return None;
    };
    text_of(&member.expression)
}

fn required(call: &CallExpression) -> Option<Text> {
    let first = call.arguments.first().and_then(Argument::as_expression)?;
    text_of(first).filter(|_| is_named(&call.callee, "require"))
}

fn text_of(expression: &Expression) -> Option<Text> {
    let value = match expression {
        Expression::StringLiteral(literal) => literal.value.as_str()?.to_string(),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first()?.value.cooked.as_ref()?.as_str()?.to_string()
        }
        _ => return None,
    };
    let at = expression.span().start;
    (!value.is_empty()).then_some(Text { value, at })
}
