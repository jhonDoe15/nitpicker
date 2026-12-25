//! Where a widened constant goes: the aliases that carry its keys on, and the positions that need the annotation.
use super::Widened;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::kind::IDENTIFIER;

/// The unannotated variable a value becomes, directly or as one side of `??`, `||`, `&&` or a conditional.
pub fn alias_of(value: Node) -> Option<Node> {
    let mut whole = value;
    while let Some(parent) = whole.parent() {
        let chooses = parent.is("LogicalExpression")
            || (parent.is("ConditionalExpression") && parent.node("test") != Some(whole));
        if !chooses {
            break;
        }
        whole = parent;
    }
    let holder = whole
        .parent()
        .filter(|holder| holder.is("VariableDeclarator") && holder.node("init") == Some(whole))?;
    holder
        .node("id")
        .filter(|id| id.is("Identifier") && id.node("typeAnnotation").is_none())
}

impl<'s> Widened<'_, '_, 's> {
    /// Whether a use of the constant expects a type the unannotated value would not have.
    pub(super) fn is_needed_by_use(&self, id: Node<'s>, value: Node) -> bool {
        let Some(symbol) = self.scopes.variable_named(id) else {
            return false;
        };
        let Some(inferred) = self.types.borrow_mut().type_at(value.start(), value.end()) else {
            return false;
        };
        self.scopes
            .references(symbol)
            .into_iter()
            .filter(|reference| reference.read)
            .any(|reference| {
                let identifier = reference.identifier;
                let mut types = self.types.borrow_mut();
                let expected = types.contextual_type(IDENTIFIER, identifier.start(), identifier.end());
                expected.is_some_and(|expected| !types.is_assignable(&inferred, &expected))
            })
    }
}
