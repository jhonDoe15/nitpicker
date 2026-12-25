//! `resolved-bindings.mts`: the variable that holds a realpath result and the statement that sets it: a `const`, or a
//! `let` that a `try` sets last and whose `catch` leaves.
use super::Scope;
use crate::typescript::rules::path_joins::containment::EXITS;
use crate::typescript::rules::path_joins::references::references_of;
use crate::typescript::rules::path_joins::text_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

fn leaving_try<'s>(assignment: Node<'s>) -> Option<Node<'s>> {
    let statement = assignment.parent().filter(|parent| parent.is("ExpressionStatement"))?;
    let block = statement
        .parent()
        .filter(|block| block.is("BlockStatement") && block.nodes("body").last() == Some(&statement))?;
    let attempt = block
        .parent()
        .filter(|parent| parent.is("TryStatement") && parent.node("block") == Some(block))?;
    let last = attempt.node("handler")?.node("body")?.nodes("body").last().copied()?;
    (attempt.node("finalizer").is_none() && EXITS.contains(&last.kind())).then_some(attempt)
}

impl<'s> Scope<'_, '_, 's> {
    fn bound_by_constant(&self, value: Node<'s>) -> Option<(SymbolId, Node<'s>)> {
        let declarator = value.parent().filter(|parent| parent.is("VariableDeclarator"))?;
        let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
        let declaration = declarator.parent()?;
        let constant =
            text_of(declaration, "kind").as_deref() == Some("const") && declaration.nodes("declarations").len() == 1;
        Some((variable_of(self.scopes, id).filter(|_| constant)?, declaration))
    }

    fn is_unset_before(&self, variable: SymbolId, attempt: Node<'s>) -> bool {
        let definitions = self.scopes.defs(variable);
        let [definition] = definitions.as_slice() else {
            return false;
        };
        definition.kind == DefKind::Variable
            && definition.node.node("init").is_none()
            && definition.node.parent().and_then(|declaration| declaration.parent()) == attempt.parent()
    }

    fn bound_by_try(&self, value: Node<'s>) -> Option<(SymbolId, Node<'s>)> {
        let assigns =
            |parent: &Node| parent.is("AssignmentExpression") && text_of(*parent, "operator").as_deref() == Some("=");
        let assignment = value.parent().filter(assigns)?;
        let left = assignment.node("left").filter(|left| left.is("Identifier"))?;
        let attempt = leaving_try(assignment)?;
        let variable = variable_of(self.scopes, left).filter(|variable| self.is_unset_before(*variable, attempt))?;
        let reads_later = references_of(self.scopes, variable).into_iter().all(|(reference, _)| {
            reference.identifier == left || (!reference.write && reference.identifier.start() >= attempt.end())
        });
        reads_later.then_some((variable, attempt))
    }

    pub fn bound_once(&self, call: Node<'s>) -> Option<(SymbolId, Node<'s>)> {
        let value = call
            .parent()
            .filter(|parent| parent.is("AwaitExpression"))
            .unwrap_or(call);
        self.bound_by_constant(value).or_else(|| self.bound_by_try(value))
    }
}
