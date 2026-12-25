//! What the compiler knows of the function a call reaches: its signature and its parameters.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Signature;
use crate::typescript::types::tables::kind;
use serde_json::json;

pub fn compiler_kind(call: Node) -> u32 {
    if call.is("NewExpression") {
        kind::NEW_EXPRESSION
    } else {
        kind::CALL_EXPRESSION
    }
}

impl Types {
    /// `getResolvedSignature` of a call or `new` expression, by its handle.
    pub fn resolved_signature(&mut self, call: &str) -> Option<Signature> {
        let found: Result<Option<Signature>, String> =
            self.session.ask("getResolvedSignature", json!({ "location": call }));
        self.answered(found)
    }

    /// The names of the parameters of the function a call reaches, without a rest parameter.
    pub fn parameter_names(&mut self, call: Node) -> Vec<String> {
        let handle = self.handle_at(Some(compiler_kind(call)), call.start(), call.end());
        let Some(signature) = handle.and_then(|handle| self.resolved_signature(&handle)) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for parameter in self.parameters_of(&signature) {
            let shape = parameter
                .value_declaration
                .as_ref()
                .and_then(|declaration| self.parameter_shape(declaration));
            if shape.is_none_or(|(_, rest)| !rest) {
                names.push(parameter.name);
            }
        }
        names
    }
}
