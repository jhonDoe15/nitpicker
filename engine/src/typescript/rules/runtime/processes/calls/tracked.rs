//! `trackedBindings` of `process-callees.mts`: the subprocess bindings at each node of a walk in the order ESLint
//! visits nodes.
use crate::typescript::rules::runtime::processes::bindings::{subprocess_bindings, with_promisified};
use crate::typescript::rules::runtime::processes::callees::promisified_binding;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;

#[derive(Clone, Copy, PartialEq)]
pub enum Tracking {
    Plain,
    PromisifiedImports,
    PromisifiedImportsAndAliases,
}

/// Calls `visit` with every node of the program, parents first and children in source order, and the bindings that
/// hold there: the aliases `const name = promisify(wrapped)` are added when their declarator is entered.
pub fn tracked<'v>(program: Node<'v>, tracking: Tracking, mut visit: impl FnMut(Node<'v>, &ModuleBindings)) {
    super::super::resolve::forget_references();
    let mut bindings = subprocess_bindings(program);
    if tracking != Tracking::Plain {
        bindings = with_promisified(program, &bindings);
    }
    let mut pending = vec![program];
    while let Some(node) = pending.pop() {
        if tracking == Tracking::PromisifiedImportsAndAliases
            && node.is("VariableDeclarator")
            && let Some((name, method)) = promisified_binding(node, &bindings)
        {
            bindings.named.insert(name, method);
        }
        visit(node, &bindings);
        let mut children = node.children();
        children.sort_by_key(|child| child.start());
        pending.extend(children.into_iter().rev());
    }
}
