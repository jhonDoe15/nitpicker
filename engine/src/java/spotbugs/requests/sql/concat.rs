//! The operands of a text being put together, and what they make of it.
use super::super::super::crypto::material::constant_variable;
use super::super::super::idioms::concat::constant;
use super::super::walk::{Domain, State};
use super::text::{Built, Part, closes, opens, separates};
use super::{INDY, Sql, Value};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

impl<'a> Sql<'_, 'a> {
    pub(super) fn text_of_constant(&self, node: Node<'a>) -> Option<String> {
        let context = self.context;
        context
            .resolver
            .constant_string(node)
            .or_else(|| context.resolver.constant_string(constant_variable(context, node)?))
    }

    pub(super) fn static_field(&self, node: Node<'a>) -> bool {
        let context = self.context;
        let field = match node.kind() {
            "identifier" => match context.resolver.binding(node, context.text(node)) {
                Some(Binding::Field(_, _, field)) => Some(field),
                _ => None,
            },
            "field_access" => node
                .child_by_field_name("object")
                .and_then(|object| context.resolver.class_name(node, context.text(object)))
                .zip(node.child_by_field_name("field"))
                .and_then(|(class, name)| context.resolver.index.field(&class, context.text(name)))
                .map(|(_, field)| field),
            _ => None,
        };
        field.is_some_and(|field| field.flags & flag::STATIC != 0)
    }

    /// One operand. `folded` is for an operand of `+`, where javac writes every constant into the text; `append`
    /// takes a number or a character as such.
    pub(super) fn part(&mut self, node: Node<'a>, state: &mut State<Value>, folded: bool) -> Part {
        let node = unwrap(node);
        let kind = self.context.resolver.type_of(node).map(|kind| kind.erased());
        let primitive = matches!(kind, Some(Type::Primitive(_)));
        if let Some(text) = self.text_of_constant(node) {
            return Part::Constant(text);
        }
        if folded && constant(self.context, node) {
            return Part::Constant(self.context.text(node).trim_matches('\'').to_string());
        }
        let string = matches!(&kind, Some(Type::Class(class, _)) if class == "java.lang.String");
        if string && self.static_field(node) {
            return Part::Fixed;
        }
        let constants = node.kind() == "ternary_expression"
            && ["consequence", "alternative"].iter().all(|side| {
                node.child_by_field_name(side)
                    .is_some_and(|value| self.text_of_constant(unwrap(value)).is_some())
            });
        let value = self.value(node, state);
        match (constants, primitive) {
            (true, _) => Part::Fixed,
            (false, true) => Part::Primitive,
            (false, false) => Part::Other(match value {
                Value::Unsafe(built) | Value::Builder(built) => built,
                Value::Text(text) => {
                    let mut built = Built::default();
                    built.constant(&text);
                    built
                }
                _ => Built::default(),
            }),
        }
    }

    /// What `+` makes of the operands, after the text a `+=` starts from.
    pub(super) fn concatenated(
        &mut self,
        held: Option<Value>,
        nodes: Vec<Node<'a>>,
        state: &mut State<Value>,
    ) -> Value {
        let mut parts: Vec<Part> = held
            .map(|value| match value {
                Value::Unsafe(built) | Value::Builder(built) => Part::Other(built),
                _ => Part::Other(Built::default()),
            })
            .into_iter()
            .collect();
        for node in nodes {
            let part = self.part(node, state, true);
            match (parts.last_mut(), part) {
                (Some(Part::Constant(before)), Part::Constant(text)) => before.push_str(&text),
                (_, part) => parts.push(part),
            }
        }
        if self.context.resolver.index.source_level < INDY {
            let mut built = Built::default();
            for part in &parts {
                built.append(part);
            }
            self.raised |= self.read && built.unsafe_part;
            return built.reported().map_or(Value::Safe, |_| Value::Unsafe(built));
        }
        self.raised |= self.read
            && parts
                .iter()
                .any(|part| matches!(part, Part::Other(_) | Part::Primitive));
        indy(&parts)
    }
}

/// One `invokedynamic`: a value is quoted when a text before it opens a quote and the next text closes it.
fn indy(parts: &[Part]) -> Value {
    let mut built = Built::default();
    let (mut open, mut inside) = (false, false);
    for part in parts {
        match part {
            Part::Constant(text) => {
                if inside && closes(text) {
                    built.quote();
                }
                built.comma |= separates(text);
                built.open |= opens(text);
                (open, inside) = (opens(text), false);
            }
            Part::Other(held) => {
                built.merge(*held);
                built.unsafe_part = true;
                open |= held.pending();
                inside = open;
            }
            Part::Primitive => {
                built.unsafe_part = true;
                inside = open;
            }
            Part::Fixed => inside = open,
        }
    }
    if !built.unsafe_part {
        return Value::Safe;
    }
    built.tracked = true;
    Value::Unsafe(built)
}
