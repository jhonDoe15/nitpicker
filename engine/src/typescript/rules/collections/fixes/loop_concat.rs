//! `loopConcatFix`: each `name = name.concat(value);` of the loop becomes a `push` of what `concat` would add.
use super::loop_plan::Write;
use super::proofs::{has_dense_definite_array_type, is_appended_as_one};
use super::reduce::{Facts, expression_text};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::is_plain_object;
use crate::typescript::rules::support::fixes::names::free_name;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

impl<'s> Facts<'_, '_, 's> {
    /// `freeName` with the base `item`.
    pub fn free_name(&self, statement: Node) -> Option<String> {
        free_name(self.scopes, &[statement], statement, "item")
    }

    fn is_single_value(&self, argument: Node) -> bool {
        if argument.is("ObjectExpression") {
            return is_plain_object(Some(argument));
        }
        argument.is("Literal") || is_appended_as_one(self.types, argument)
    }

    fn concat_statement(&self, write: &Write<'s>, name: &str) -> Option<String> {
        let argument = *write.tail.first()?;
        if argument.is("ArrayExpression") {
            let elements = argument.list("elements");
            let items: Vec<Node> = elements
                .iter()
                .flatten()
                .filter(|element| !element.is("SpreadElement"))
                .copied()
                .collect();
            if items.len() != elements.len() || items.is_empty() {
                return None;
            }
            let texts: Vec<String> = items.iter().map(|item| expression_text(self.context, *item)).collect();
            return Some(format!("{name}.push({});", texts.join(", ")));
        }
        if self.is_single_value(argument) {
            return Some(format!("{name}.push({});", expression_text(self.context, argument)));
        }
        let item = self.free_name(write.statement)?;
        has_dense_definite_array_type(self.types, argument).then(|| {
            format!(
                "for (const {item} of {}) {name}.push({item});",
                expression_text(self.context, argument)
            )
        })
    }

    /// The `pushOntoArray` suggestion's edits for the accumulator `symbol`.
    pub fn loop_concat_fix(&self, symbol: SymbolId) -> Option<Vec<Edit>> {
        self.loop_plan(symbol, |write, name| self.concat_statement(write, name))
    }
}
