//! The parameters of a called function that take an abort signal, itself or in an options object.
use super::calls::compiler_kind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::type_flags;

const SIGNAL: &str = "signal";
const NOTHING: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;

fn is_signal_key(property: Node) -> bool {
    let key = property.node("key").filter(|_| !property.flag("computed"));
    key.is_some_and(|key| {
        if key.is("Identifier") {
            key.name().as_deref() == Some(SIGNAL)
        } else {
            key.is("Literal") && key.text("value").as_deref() == Some(SIGNAL)
        }
    })
}

fn supplies_signal(argument: Option<Node>) -> bool {
    let Some(argument) = argument else { return false };
    !argument.is("ObjectExpression")
        || argument
            .nodes("properties")
            .into_iter()
            .any(|property| property.is("SpreadElement") || is_signal_key(property))
}

impl Types {
    fn has_signal_property(&mut self, kind: &Type) -> bool {
        let parts = self.union_members(kind);
        parts.iter().filter(|part| part.flags & NOTHING == 0).any(|part| {
            let Some(property) = self
                .property(part, SIGNAL)
                .filter(|property| !property.declarations.is_empty())
            else {
                return false;
            };
            self.type_of_symbol(&property)
                .is_some_and(|kind| self.is_abort_signal(&kind))
        })
    }

    fn missed_signal(&mut self, parameter: &Symbol, argument: Option<Node>) -> Option<String> {
        let declaration = parameter.value_declaration.as_ref()?;
        if self.parameter_shape(declaration).is_some_and(|(_, rest)| rest) {
            return None;
        }
        let kind = self.type_of_symbol(parameter)?;
        if argument.is_none() && self.is_abort_signal(&kind) {
            return Some(parameter.name.clone());
        }
        (!supplies_signal(argument) && self.has_signal_property(&kind)).then(|| format!("{}.{SIGNAL}", parameter.name))
    }

    /// The first parameter of a called function that takes an abort signal and does not get one.
    pub fn unforwarded_signal(&mut self, call: Node) -> Option<String> {
        let arguments = call.nodes("arguments");
        if arguments.iter().any(|argument| argument.is("SpreadElement")) {
            return None;
        }
        let handle = self.handle_at(Some(compiler_kind(call)), call.start(), call.end())?;
        let signature = self.resolved_signature(&handle)?;
        let parameters = self.parameters_of(&signature);
        parameters
            .iter()
            .enumerate()
            .find_map(|(index, parameter)| self.missed_signal(parameter, arguments.get(index).copied()))
    }
}
