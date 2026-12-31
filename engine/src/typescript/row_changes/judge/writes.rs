//! A value given to a row under a name its model does not have.
use super::{Change, Judge};
use crate::typescript::row_changes::models::{Inside, Model, World};
use crate::typescript::row_changes::values::syntax::{argument, bare, entries, object, string};
use crate::typescript::row_changes::values::{Doc, Library};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentOperator, AssignmentTarget, CallExpression, Expression};
use oxc_span::Span;

/// How the value was given.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Assigned,
    Set,
}

impl<'a> Judge<'_, '_, 'a> {
    pub fn written(&mut self, file: usize, kind: AstKind<'a>) -> Option<Change> {
        match kind {
            AstKind::AssignmentExpression(assignment) if assignment.operator == AssignmentOperator::Assign => {
                let (held, name) = match &assignment.left {
                    AssignmentTarget::StaticMemberExpression(member) => (&member.object, member.property.name.as_str()),
                    AssignmentTarget::ComputedMemberExpression(member) => (&member.object, string(&member.expression)?),
                    _ => return None,
                };
                self.unknown(file, assignment.span, held, &[name], How::Assigned)
            }
            AstKind::CallExpression(call) => self.written_by_call(file, call),
            _ => None,
        }
    }

    fn written_by_call(&mut self, file: usize, call: &'a CallExpression<'a>) -> Option<Change> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let first = argument(&call.arguments, 0)?;
        let keys = |value: &'a Expression<'a>| -> Vec<&'a str> {
            object(value).map_or_else(Vec::new, |found| {
                entries(found).0.into_iter().map(|(name, _)| name).collect()
            })
        };
        match member.property.name.as_str() {
            "assign" if matches!(&member.object, Expression::Identifier(name) if name.name == "Object") => {
                let names: Vec<&str> = call
                    .arguments
                    .iter()
                    .skip(1)
                    .filter_map(|one| one.as_expression())
                    .flat_map(keys)
                    .collect();
                self.unknown(file, call.span, first, &names, How::Assigned)
            }
            "set" => {
                let (names, options) = match string(first) {
                    Some(name) => (vec![name], 2),
                    None => (keys(first), 1),
                };
                if call.arguments.len() > options {
                    return None;
                }
                self.unknown(file, call.span, &member.object, &names, How::Set)
            }
            _ => None,
        }
    }

    fn unknown(
        &mut self,
        file: usize,
        at: Span,
        held: &'a Expression<'a>,
        names: &[&'a str],
        how: How,
    ) -> Option<Change> {
        let doc = self.row(file, held)?;
        let field = names.iter().copied().find(|name| self.is_unknown(&doc, name))?;
        let shape = self.flow.world.shape(doc.model);
        if shape.hooks_unread {
            return None;
        }
        let mongoose = self.flow.world.models[doc.model].library == Library::Mongoose;
        let loose = shape.loose || mongoose && self.flow.world.loose;
        if loose && (how == How::Set || doc.made) {
            return None;
        }
        if self
            .reading
            .read_by_model(self.flow.project, &self.flow.world, doc.model, field)
        {
            return None;
        }
        let seen = self.lost(file, bare(held), field, at)?;
        if loose && !seen.saved || !seen.used {
            return None;
        }
        let model: &Model = &self.flow.world.models[doc.model];
        let held = self.text(file, held);
        let name = &model.name;
        let message = match model.library {
            Library::Mongoose => format!(
                "`{field}` is not in the schema of `{name}`, so the Mongoose document neither sends nor saves it. Add \
                 it to the schema, or send it beside a copy: `{{ ...{held}.toObject(), {field} }}`."
            ),
            Library::Sequelize => format!(
                "`{field}` is not a column of `{name}`, so the Sequelize instance neither sends nor saves it. Add it \
                 to the model, or send it beside a copy: `{{ ...{held}.toJSON(), {field} }}`."
            ),
        };
        Some(Change {
            at,
            model: doc.model,
            subject: self.subject(&doc, field),
            behaviour: "unknown-field-dropped",
            message,
        })
    }

    fn is_unknown(&self, doc: &Doc, name: &str) -> bool {
        let world = &self.flow.world;
        let shape = world.shape(doc.model);
        let mongoose = world.models[doc.model].library == Library::Mongoose;
        if shape.open_all || shape.open_fields || mongoose && world.global_plugin {
            return false;
        }
        let first = name.split('.').next().unwrap_or(name);
        if World::is_reserved(first) || world.is_own(doc.model, first) || !mongoose && world.may_be_a_key(first) {
            return false;
        }
        match world.at(doc.model, &doc.path) {
            Some(Inside::Fields(fields)) => !fields.contains_key(first),
            _ => false,
        }
    }
}
