//! `no-child-wait-after-local-work`: waiting on a child process after in-process work it does not depend on. Ported
//! from `no-child-wait-after-local-work.mts`.
use super::child_steps::{step_call, ChildStarter};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;
use crate::typescript::rules::Context;

const RULE: &str = "no-child-wait-after-local-work";
const MESSAGE: &str = "This waits for a child process after in-process work that the child does not read, and the two results are only combined later. The parent keeps the memory that work grew (V8 does not give the pages back) while the child runs, so the machine holds both peaks at once. Run the child step first and the in-process step after it; the result keeps its order.";

struct Step<'v> {
    statement: Node<'v>,
    id: Node<'v>,
    child: bool,
    plain: bool,
}

struct Scan<'s, 'a, 'v> {
    env: Env<'s, 'a, 'v>,
    bindings: &'s ModuleBindings,
    starter: &'s ChildStarter,
}

impl<'v> Scan<'_, '_, 'v> {
    fn step_of(&self, statement: Node<'v>) -> Option<Step<'v>> {
        let declarations = statement.nodes("declarations");
        let [declarator] = declarations.as_slice() else { return None };
        if !statement.is("VariableDeclaration") {
            return None;
        }
        let call = step_call(declarator.node("init"))?;
        let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
        let plain = call.node("callee").is_some_and(|callee| callee.is("Identifier"));
        Some(Step { statement, id, child: self.starter.starts_child(self.env, call, self.bindings), plain })
    }

    fn references(&self, id: Node<'v>) -> Vec<Node<'v>> {
        let name = id.name().unwrap_or_default();
        let references = references_of(self.env, id, &name);
        references.into_iter().map(|reference| reference.identifier).filter(|identifier| identifier.is("Identifier") && *identifier != id).collect()
    }

    fn read_in(&self, step: &Step<'v>, statement: Node<'v>) -> bool {
        self.references(step.id).into_iter().any(|identifier| statement.contains(identifier))
    }

    fn combined(&self, local: &Step<'v>, child: &Step<'v>) -> bool {
        let child_reads = self.references(child.id);
        self.references(local.id).into_iter().any(|identifier| {
            identifier.ancestors().any(|ancestor| {
                ancestor.is("ArrayExpression") && !child.statement.contains(ancestor) && child_reads.iter().any(|read| ancestor.contains(*read))
            })
        })
    }

    fn check(&self, body: Node<'v>) -> Vec<Node<'v>> {
        let steps: Vec<Step<'v>> = body.nodes("body").into_iter().filter_map(|statement| self.step_of(statement)).collect();
        let waits = |index: usize, step: &Step<'v>| {
            step.child
                && steps[..index].iter().any(|local| !local.child && local.plain && !self.read_in(local, step.statement) && self.combined(local, step))
        };
        steps.iter().enumerate().filter(|(index, step)| waits(*index, step)).map(|(_, step)| step.statement).collect()
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env { scopes, source: context.file.text };
    let bindings = subprocess_bindings(view.program());
    let starter = ChildStarter::default();
    let scan = Scan { env, bindings: &bindings, starter: &starter };
    let mut found = Vec::new();
    for function in view.nodes().filter(|node| matches!(node.kind(), "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression")) {
        if let Some(body) = function.node("body").filter(|body| body.is("BlockStatement")) {
            found.extend(scan.check(body).into_iter().map(|statement| (statement.start(), statement.end())));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
