//! `delete` of a field that the model stores.
use super::{Change, Judge};
use crate::typescript::row_changes::models::{Field, Inside};
use crate::typescript::row_changes::values::syntax::{
    argument, bare, is_empty, object as object_of, property, string, strings,
};
use crate::typescript::row_changes::values::{Doc, Library};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, ChainElement, Expression, UnaryOperator};
use oxc_span::{GetSpan, Span};

type Deleted<'a> = (&'a Expression<'a>, Vec<&'a str>);

impl<'a> Judge<'_, '_, 'a> {
    pub fn deleted(&mut self, file: usize, kind: AstKind<'a>) -> Option<Change> {
        let (at, (object, names)) = match kind {
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                (unary.span, self.target(file, bare(&unary.argument))?)
            }
            AstKind::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = &call.callee else {
                    return None;
                };
                let reflect = matches!(&member.object, Expression::Identifier(name) if name.name == "Reflect");
                if !reflect || member.property.name != "deleteProperty" {
                    return None;
                }
                let name = argument(&call.arguments, 1).and_then(string)?;
                (call.span, (argument(&call.arguments, 0)?, vec![name]))
            }
            _ => return None,
        };
        let doc = self.row(file, object)?;
        let field = names.iter().copied().find(|name| self.is_kept(&doc, name))?;
        if self.is_emptied(file, at, object, field) {
            return None;
        }
        let model = &self.flow.world.models[doc.model];
        let (kind, empty) = match model.library {
            Library::Mongoose => (model.kind(), "undefined"),
            Library::Sequelize => (model.kind(), "null"),
        };
        let copy = if model.library == Library::Mongoose {
            "toObject"
        } else {
            "toJSON"
        };
        let held = self.text(file, object);
        let whole = self.whole(file, object);
        let message = format!(
            "`delete` removes nothing here: `{held}` is a {kind}, which keeps `{field}` inside, so it stays in \
             everything that is sent or saved. Delete it from a copy, `{whole}.{copy}()`. To remove it from the \
             database as well, set it to `{empty}` and save."
        );
        Some(Change {
            at,
            model: doc.model,
            subject: self.subject(&doc, field),
            behaviour: "delete-keeps-field",
            message,
        })
    }

    /// The object and the names that `delete <target>` is about.
    fn target(&mut self, file: usize, target: &'a Expression<'a>) -> Option<Deleted<'a>> {
        match target {
            Expression::StaticMemberExpression(member) => Some((&member.object, vec![member.property.name.as_str()])),
            Expression::ComputedMemberExpression(member) => {
                Some((&member.object, self.spelled_names(file, bare(&member.expression))?))
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    Some((&member.object, vec![member.property.name.as_str()]))
                }
                ChainElement::ComputedMemberExpression(member) => {
                    Some((&member.object, self.spelled_names(file, bare(&member.expression))?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The names a key may be, when the code spells them out.
    fn spelled_names(&mut self, file: usize, key: &'a Expression<'a>) -> Option<Vec<&'a str>> {
        if let Some(name) = string(key) {
            return Some(vec![name]);
        }
        let Expression::Identifier(name) = key else {
            return None;
        };
        let nodes = &self.flow.project.files[file].nodes;
        let symbol = nodes.symbol(name)?;
        let declaration = nodes.semantic.scoping().symbol_declaration(symbol);
        let parent = nodes.semantic.nodes().parent_node(declaration);
        let list = match nodes.semantic.nodes().kind(declaration) {
            AstKind::VariableDeclarator(_) => match nodes.semantic.nodes().parent_node(parent.id()).kind() {
                AstKind::ForOfStatement(each) => &each.right,
                _ => return None,
            },
            AstKind::FormalParameter(_) => {
                let function = nodes.semantic.nodes().parent_node(parent.id());
                let AstKind::CallExpression(call) = nodes.above(function.id()).1 else {
                    return None;
                };
                match &call.callee {
                    Expression::StaticMemberExpression(member) if member.property.name == "forEach" => &member.object,
                    _ => return None,
                }
            }
            _ => return None,
        };
        let list = match bare(list) {
            Expression::Identifier(list) => nodes.initializer(list)?,
            list => list,
        };
        strings(list)
    }

    /// Whether the row holds this field and sends it, so that a `delete` would hide it if it worked.
    fn is_kept(&self, doc: &Doc, name: &str) -> bool {
        let world = &self.flow.world;
        let shape = world.shape(doc.model);
        let mongoose = world.models[doc.model].library == Library::Mongoose;
        let stored = match world.at(doc.model, &doc.path) {
            Some(Inside::Map) => true,
            Some(Inside::Fields(fields)) => match fields.get(name) {
                Some(Field::Virtual) => false,
                Some(Field::Association { .. }) => doc.populated.contains_key(name),
                Some(_) => true,
                None => doc.path.is_empty() && world.is_own(doc.model, name),
            },
            None => false,
        };
        if !stored || shape.open_all || shape.all_unsent || mongoose && world.global_plugin {
            return false;
        }
        let dotted = doc
            .path
            .iter()
            .map(String::as_str)
            .chain([name])
            .collect::<Vec<_>>()
            .join(".");
        let listed = |names: &std::collections::BTreeSet<String>| names.contains(&dotted) || names.contains(name);
        if listed(&shape.unsent) || mongoose && (world.all_global_unsent || listed(&world.global_unsent)) {
            return false;
        }
        let selection = &doc.selection;
        let first = doc.path.first().map_or(name, String::as_str);
        let asked = selection.with.contains(first) || selection.with.contains(&dotted);
        if shape.unselected.contains(&dotted) && !asked && !doc.made && !selection.unscoped {
            return false;
        }
        let chosen = selection
            .only
            .as_ref()
            .is_none_or(|only| only.contains(first) || asked || first == "_id");
        chosen && !selection.unsure && !selection.without.contains(first) && !selection.without.contains(&dotted)
    }

    /// Whether the same function also empties the field, which does what the `delete` was meant to do.
    fn is_emptied(&mut self, file: usize, at: Span, object: &'a Expression<'a>, field: &str) -> bool {
        let held = self.text(file, object);
        let found = &self.flow.project.files[file];
        let Some(id) = found.id(at) else { return false };
        let region = found
            .nodes
            .function(id)
            .map_or(found.parsed.program.span, |function| found.kind(function).span());
        let same = |other: &'a Expression<'a>| {
            let span = bare(other).span();
            &found.parsed.text[span.start as usize..span.end as usize] == held
        };
        found.nodes.within(region).any(|(_, kind)| match kind {
            AstKind::AssignmentExpression(assignment) if is_empty(&assignment.right) => match &assignment.left {
                AssignmentTarget::StaticMemberExpression(member) => {
                    member.property.name == field && same(&member.object)
                }
                _ => false,
            },
            AstKind::CallExpression(call) => match &call.callee {
                Expression::StaticMemberExpression(member) => {
                    let first = argument(&call.arguments, 0);
                    let listed = || {
                        let given = first.and_then(object_of).and_then(|found| property(found, field));
                        given.is_some_and(is_empty)
                    };
                    let named =
                        || first.and_then(string) == Some(field) && argument(&call.arguments, 1).is_some_and(is_empty);
                    matches!(member.property.name.as_str(), "set" | "setDataValue")
                        && same(&member.object)
                        && (named() || listed())
                }
                _ => false,
            },
            _ => false,
        })
    }
}
