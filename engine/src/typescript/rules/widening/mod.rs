//! `no-known-value-widening`: a `const` annotated `unknown`, `object`, `{}` or an open dictionary although its value's
//! type is known (or every key of the dictionary is written there and never opened later), and a local `unknown`
//! type predicate called on a value TypeScript already knows to be of the predicate's type.
mod annotations;
mod predicates;
mod uses;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use annotations::{Widening, bare, has_written_keys, is_empty_collection, is_literal_value, widening_kind};
use std::cell::RefCell;

const RULE: &str = "no-known-value-widening";
const OPEN: u32 = type_flags::ANY | type_flags::UNKNOWN | type_flags::NEVER;

fn widened_message(kind: Widening, name: &str, annotation: &str) -> String {
    match kind {
        Widening::Dictionary => format!(
            "`{name}` is annotated `{annotation}`, an open dictionary, although every key is written here, so each read loses the known keys and value types. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies {annotation}`. An exception fits only when keys are added later."
        ),
        Widening::Opaque => format!(
            "`{name}` is annotated `{annotation}` although the type of its value is known, so every use needs a cast or a guard to get the type back. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies` against the wider type. An exception fits only when the value is genuinely opaque to this code."
        ),
    }
}

struct Widened<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    types: &'c RefCell<Types>,
    text: &'c str,
}

impl<'s> Widened<'_, '_, 's> {
    fn text_of(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn is_imported_name(&self, value: Node) -> bool {
        if !value.is("Identifier") {
            return false;
        }
        let Some(name) = value.name() else { return false };
        let symbol = self.scopes.find_by_name(&name, value);
        symbol
            .and_then(|symbol| self.scopes.defs(symbol).into_iter().next())
            .is_some_and(|definition| definition.kind == DefKind::ImportBinding)
    }

    fn has_known_type(&self, value: Node) -> bool {
        if self.is_imported_name(value) || is_empty_collection(value) {
            return false;
        }
        let mut types = self.types.borrow_mut();
        if !types.asks_types() {
            return is_literal_value(value);
        }
        let found = types.type_at(value.start(), value.end());
        found.is_some_and(|kind| kind.flags & OPEN == 0)
    }

    fn is_written_member(member: Node) -> bool {
        let Some(parent) = member.parent() else { return false };
        (parent.is("AssignmentExpression") && parent.node("left") == Some(member))
            || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("delete"))
            || parent.is("UpdateExpression")
    }

    fn is_assign_target(&self, identifier: Node) -> bool {
        let Some(parent) = identifier.parent().filter(|parent| parent.is("CallExpression")) else {
            return false;
        };
        parent.list("arguments").first().copied().flatten() == Some(identifier)
            && parent
                .node("callee")
                .is_some_and(|callee| self.text_of(callee) == "Object.assign")
    }

    fn opens_keys_at(&self, identifier: Node) -> bool {
        let member = identifier
            .parent()
            .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(identifier));
        let opens_keys = member.is_some_and(|member| {
            Self::is_written_member(member)
                || (member.flag("computed") && !member.node("property").is_some_and(|property| property.is("Literal")))
        });
        opens_keys || (identifier.is("Identifier") && self.is_assign_target(identifier))
    }

    fn uses_open_keys(&self, id: Node<'s>) -> bool {
        let mut names = vec![id];
        let mut index = 0;
        while index < names.len() {
            let symbol = self.scopes.variable_named(names[index]);
            index += 1;
            for reference in symbol.into_iter().flat_map(|symbol| self.scopes.references(symbol)) {
                if self.opens_keys_at(reference.identifier) {
                    return true;
                }
                if let Some(alias) = uses::alias_of(reference.identifier)
                    && !names.contains(&alias)
                {
                    names.push(alias);
                }
            }
        }
        false
    }

    fn dictionary_holds(&self, declarator: Node, id: Node<'s>, init: Node) -> bool {
        let exported = declarator
            .parent()
            .and_then(|declaration| declaration.parent())
            .is_some_and(|holder| holder.is("ExportNamedDeclaration"));
        !exported && has_written_keys(init) && !self.uses_open_keys(id)
    }

    /// The widening a declarator writes and the annotation node it reports, when the value's type is known.
    fn widened(&self, declarator: Node<'s>) -> Option<(Widening, Node<'s>, Node<'s>)> {
        let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
        let annotation = id.node("typeAnnotation")?;
        let kind = widening_kind(annotation.node("typeAnnotation")?)?;
        let constant = declarator
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
        let init = declarator.node("init").filter(|_| constant)?;
        let holds = match kind {
            Widening::Dictionary => self.dictionary_holds(declarator, id, init),
            Widening::Opaque => self.has_known_type(init),
        };
        (holds && !self.is_needed_by_use(id, init)).then_some((kind, id, annotation))
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let widened = Widened {
        scopes,
        types,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes() {
        if node.is("VariableDeclarator")
            && let Some((kind, id, annotation)) = widened.widened(node)
        {
            let written = annotation
                .node("typeAnnotation")
                .map_or("", |written| widened.text_of(bare(written)));
            let message = widened_message(kind, &id.name().unwrap_or_default(), written);
            found.push((annotation.start(), annotation.end(), message));
        }
        if node.is("CallExpression")
            && let Some(message) = predicates::known_predicate_call(&widened, node)
        {
            found.push((node.start(), node.end(), message));
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
