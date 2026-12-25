//! `resolved-paths.mts`: `const real = realpathSync(joined)` followed, after nothing but path values, by a
//! check that leaves when `real` is outside and reaches it in no other way first, or by an `if` that is the only
//! place that uses it once it is known to be inside.
mod bindings;

use super::Scope;
use super::containment::{Check, Containment, EXITS};
use super::guard_calls::calls_throwing_guard;
use super::references::references_of;
use super::text_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::imported_callee_name;
use oxc_semantic::SymbolId;

fn within(node: Node, outer: Node) -> bool {
    node.start() >= outer.start() && node.end() <= outer.end()
}

fn is_handed_on(identifier: Node) -> bool {
    identifier
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.nodes("arguments").contains(&identifier))
}

fn branch_of(guard: Node) -> Option<(Node, Node)> {
    guard
        .is("IfStatement")
        .then(|| Some((guard.node("test")?, guard.node("consequent")?)))
        .flatten()
}

impl<'s> Scope<'_, '_, 's> {
    fn realpath_name(&self, call: Node) -> Option<String> {
        let name = call
            .node("callee")
            .and_then(|callee| imported_callee_name(callee, &self.fs))?;
        let awaited = call.parent().is_some_and(|parent| parent.is("AwaitExpression"));
        let resolves = matches!(name.as_str(), "realpath" | "realpathSync") && call.list("arguments").len() == 1;
        (resolves && (awaited || name.ends_with("Sync"))).then_some(name)
    }

    fn pure_parts(&self, value: Node<'s>) -> Option<Vec<Option<Node<'s>>>> {
        match value.kind() {
            "Identifier" | "Literal" => Some(Vec::new()),
            "AwaitExpression" => Some(vec![value.node("argument")]),
            "MemberExpression" => (!value.flag("computed")).then(|| vec![value.node("object")]),
            "BinaryExpression" => (text_of(value, "operator").as_deref() == Some("+"))
                .then(|| vec![value.node("left"), value.node("right")]),
            "CallExpression" => (self.realpath_name(value).is_some() || self.path_callee(value).is_some())
                .then(|| value.list("arguments")),
            _ => None,
        }
    }

    fn is_pure_value(&self, node: Node<'s>) -> bool {
        let mut pending = vec![Some(node)];
        while let Some(value) = pending.pop() {
            let Some(parts) = value.and_then(|value| self.pure_parts(value)) else {
                return false;
            };
            pending.extend(parts);
        }
        true
    }

    fn only_derives_paths(&self, statement: Node<'s>) -> bool {
        statement.is("VariableDeclaration")
            && statement.nodes("declarations").into_iter().all(|declarator| {
                declarator.node("id").is_some_and(|id| id.is("Identifier"))
                    && declarator.node("init").is_some_and(|init| self.is_pure_value(init))
            })
    }

    fn uses_early(&self, check: &Check<'_, '_, '_, 's>, test: Node<'s>, wanted: Containment) -> bool {
        let operands = check.check_operands(test, wanted);
        let last_check = operands.iter().rposition(|(_, checks)| *checks).unwrap_or(0);
        let early: Vec<Node> = operands[..last_check]
            .iter()
            .filter(|(_, checks)| !checks)
            .map(|(node, _)| *node)
            .collect();
        references_of(self.scopes, check.variable)
            .into_iter()
            .any(|(reference, _)| early.iter().any(|node| within(reference.identifier, *node)))
    }

    fn uses_before_known_inside(&self, check: &Check<'_, '_, '_, 's>, guard: Node<'s>) -> bool {
        let Some((test, consequent)) = branch_of(guard) else {
            return false;
        };
        self.uses_early(check, test, Containment::Outside)
            || references_of(self.scopes, check.variable)
                .into_iter()
                .any(|(reference, _)| within(reference.identifier, consequent) && is_handed_on(reference.identifier))
    }

    /// The variable and the constants between it and its check that are built from it.
    fn derived_from(&self, variable: SymbolId, statements: &[Node<'s>]) -> Vec<SymbolId> {
        let mut derived = vec![variable];
        for declarator in statements.iter().flat_map(|statement| statement.nodes("declarations")) {
            let Some(init) = declarator.node("init") else { continue };
            let reads = derived.iter().any(|known| {
                references_of(self.scopes, *known)
                    .into_iter()
                    .any(|(reference, _)| within(reference.identifier, init))
            });
            let declared = declarator.node("id").and_then(|id| variable_of(self.scopes, id));
            derived.extend(declared.filter(|_| reads));
        }
        derived
    }

    fn used_only_inside(
        &self,
        check: &Check<'_, '_, '_, 's>,
        guard: Node<'s>,
        derived: &[SymbolId],
        resolved: Node<'s>,
    ) -> bool {
        let Some((test, consequent)) = branch_of(guard) else {
            return false;
        };
        check.proves(test, Containment::Inside)
            && !self.uses_early(check, test, Containment::Inside)
            && derived
                .iter()
                .flat_map(|known| references_of(self.scopes, *known))
                .all(|(reference, _)| {
                    let start = reference.identifier.start();
                    (resolved.start() <= start && start < test.end()) || within(reference.identifier, consequent)
                })
    }

    pub fn is_checked_once_resolved(&self, sink: Node<'s>, argument: Node<'s>) -> bool {
        if self.realpath_name(sink).is_none() || sink.list("arguments").first().copied().flatten() != Some(argument) {
            return false;
        }
        let Some((variable, statement)) = self.bound_once(sink) else {
            return false;
        };
        let Some(block) = statement.parent() else { return false };
        let statements = block.nodes(if block.is("SwitchCase") { "consequent" } else { "body" });
        let Some(at) = statements.iter().position(|known| *known == statement) else {
            return false;
        };
        let check = Check { scope: self, variable };
        let later = &statements[at + 1..];
        let Some(at) = later.iter().position(|statement| !self.only_derives_paths(*statement)) else {
            return false;
        };
        let guard = later[at];
        if check.leaves_when_outside(guard, &EXITS) || calls_throwing_guard(&check, guard) {
            return !self.uses_before_known_inside(&check, guard);
        }
        self.used_only_inside(&check, guard, &self.derived_from(variable, &later[..at]), statement)
    }
}
