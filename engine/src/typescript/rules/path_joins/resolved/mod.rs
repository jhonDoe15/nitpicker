//! `resolved-paths.mts`: `const real = realpathSync(joined)` followed, after nothing but path values, by a
//! check that leaves when `real` is outside and reaches it in no other way first.
use super::Scope;
use super::containment::{Check, EXITS};
use super::guard_calls::calls_throwing_guard;
use super::references::references_of;
use super::text_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::imported_callee_name;

fn within(node: Node, outer: Node) -> bool {
    node.start() >= outer.start() && node.end() <= outer.end()
}

fn is_handed_on(identifier: Node) -> bool {
    identifier.parent().is_some_and(|parent| parent.is("CallExpression") && parent.nodes("arguments").contains(&identifier))
}

impl<'s> Scope<'_, '_, 's> {
    fn realpath_name(&self, call: Node) -> Option<String> {
        let name = call.node("callee").and_then(|callee| imported_callee_name(callee, &self.fs))?;
        let awaited = call.parent().is_some_and(|parent| parent.is("AwaitExpression"));
        let resolves = matches!(name.as_str(), "realpath" | "realpathSync") && call.list("arguments").len() == 1;
        (resolves && (awaited || name.ends_with("Sync"))).then_some(name)
    }

    fn pure_parts(&self, value: Node<'s>) -> Option<Vec<Option<Node<'s>>>> {
        match value.kind() {
            "Identifier" | "Literal" => Some(Vec::new()),
            "AwaitExpression" => Some(vec![value.node("argument")]),
            "MemberExpression" => (!value.flag("computed")).then(|| vec![value.node("object")]),
            "BinaryExpression" => (text_of(value, "operator").as_deref() == Some("+")).then(|| vec![value.node("left"), value.node("right")]),
            "CallExpression" => (self.realpath_name(value).is_some() || self.path_callee(value).is_some()).then(|| value.list("arguments")),
            _ => None,
        }
    }

    fn is_pure_value(&self, node: Node<'s>) -> bool {
        let mut pending = vec![Some(node)];
        while let Some(value) = pending.pop() {
            let Some(parts) = value.and_then(|value| self.pure_parts(value)) else { return false };
            pending.extend(parts);
        }
        true
    }

    fn only_derives_paths(&self, statement: Node<'s>) -> bool {
        statement.is("VariableDeclaration")
            && statement.nodes("declarations").into_iter().all(|declarator| {
                declarator.node("id").is_some_and(|id| id.is("Identifier")) && declarator.node("init").is_some_and(|init| self.is_pure_value(init))
            })
    }

    fn uses_before_known_inside(&self, check: &Check<'_, '_, '_, 's>, guard: Node<'s>) -> bool {
        let (Some(test), Some(consequent)) = (guard.node("test").filter(|_| guard.is("IfStatement")), guard.node("consequent")) else { return false };
        let operands = check.outside_operands(test);
        let last_check = operands.iter().rposition(|(_, checks)| *checks).unwrap_or(0);
        let early: Vec<Node> = operands[..last_check].iter().filter(|(_, checks)| !checks).map(|(node, _)| *node).collect();
        references_of(self.scopes, check.variable).into_iter().any(|(reference, _)| {
            let identifier = reference.identifier;
            early.iter().any(|node| within(identifier, *node)) || (within(identifier, consequent) && is_handed_on(identifier))
        })
    }

    pub fn is_checked_once_resolved(&self, sink: Node<'s>, argument: Node<'s>) -> bool {
        if self.realpath_name(sink).is_none() || sink.list("arguments").first().copied().flatten() != Some(argument) {
            return false;
        }
        let value = sink.parent().filter(|parent| parent.is("AwaitExpression")).unwrap_or(sink);
        let Some(declarator) = value.parent().filter(|parent| parent.is("VariableDeclarator")) else { return false };
        let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else { return false };
        let constant = |declaration: &Node| text_of(*declaration, "kind").as_deref() == Some("const") && declaration.nodes("declarations").len() == 1;
        let Some(declaration) = declarator.parent().filter(constant) else { return false };
        let (Some(variable), Some(block)) = (variable_of(self.scopes, id), declaration.parent()) else { return false };
        let statements = block.nodes(if block.is("SwitchCase") { "consequent" } else { "body" });
        let Some(at) = statements.iter().position(|statement| *statement == declaration) else { return false };
        let check = Check { scope: self, variable };
        let guard = statements[at + 1..].iter().find(|statement| !self.only_derives_paths(**statement));
        guard.is_some_and(|guard| {
            (check.leaves_when_outside(*guard, &EXITS) || calls_throwing_guard(&check, *guard)) && !self.uses_before_known_inside(&check, *guard)
        })
    }
}
