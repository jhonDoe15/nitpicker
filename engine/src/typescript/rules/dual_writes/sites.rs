//! The calls of a unit with their effects, and `publishesAfterCommit`: whether a publish sits in an
//! `afterCommit` hook or every write was committed before it, or while the transaction of a write is open.
use super::no_dual_write::Check;
use crate::typescript::rules::effects::tags::{Effects, has};
use crate::typescript::rules::held_scopes::estree_calls::{call_view, calls_within, is_function};
use crate::typescript::rules::held_scopes::scopes::{
    HeldScope, Role, ScopeKind, body_index, callee_method, closes, held_scope,
};
use crate::typescript::rules::support::view::Node;
use std::rc::Rc;

#[derive(Clone)]
pub struct Site<'v> {
    pub call: Node<'v>,
    pub effects: Rc<Effects>,
}

pub fn sites_with<'s, 'v>(sites: &'s [Site<'v>], tag: &str, excluded: &[&str]) -> Vec<Site<'v>> {
    sites
        .iter()
        .filter(|site| has(&site.effects, tag) && !excluded.iter().any(|other| has(&site.effects, other)))
        .cloned()
        .collect()
}

fn is_callback(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

fn is_in_after_commit_hook(call: Node, unit: Node) -> bool {
    call.ancestors()
        .filter(|ancestor| is_callback(*ancestor) && unit.contains(*ancestor) && *ancestor != unit)
        .any(|function| {
            let Some(parent) = function.parent().filter(|parent| parent.is("CallExpression")) else {
                return false;
            };
            let callee = parent.node("callee").filter(|callee| callee.is("MemberExpression"));
            parent.nodes("arguments").contains(&function)
                && callee
                    .and_then(|callee| callee.node("property"))
                    .and_then(|property| property.name())
                    .as_deref()
                    == Some("afterCommit")
        })
}

const RUNNER_BEGINS: [&str; 2] = ["startTransaction", "beginTransaction"];
const RUNNER_ENDS: [&str; 4] = ["commit", "commitTransaction", "rollback", "rollbackTransaction"];

/// `handedOn`: an argument, and the values of an options object, as in `{ transaction: t }`.
fn handed_on(argument: Node) -> Vec<Node> {
    if argument.is("ObjectExpression") {
        return argument
            .nodes("properties")
            .into_iter()
            .filter_map(|property| property.node("value"))
            .collect();
    }
    vec![argument]
}

/// `clientUses`: the names a call may reach its transaction by: the start of its chain and what it is given.
fn client_uses(call: Node) -> Vec<Node> {
    let given = call
        .nodes("arguments")
        .into_iter()
        .flat_map(handed_on)
        .filter(|value| value.is("Identifier"));
    call_view(call)
        .and_then(|view| view.root)
        .into_iter()
        .chain(given)
        .collect()
}

/// `isSurelyOpen`: a callback runs inside its transaction, and a range does when a query runner began it and no
/// call that may end it comes before the publish.
fn is_surely_open<'v>(scope: &HeldScope<'v>, publish: Node<'v>) -> bool {
    if runs_in_callback(scope) {
        return true;
    }
    let method_in =
        |call: Node, names: &[&str]| callee_method(call).is_some_and(|method| names.contains(&method.as_str()));
    let between = |call: &Node| call.start() >= scope.opener.end() && call.end() <= publish.start();
    let ended = calls_within(scope.root)
        .into_iter()
        .filter(between)
        .any(|call| method_in(call, &RUNNER_ENDS));
    method_in(scope.opener, &RUNNER_BEGINS) && !ended
}

fn runs_in_callback(scope: &HeldScope) -> bool {
    scope
        .opener
        .nodes("arguments")
        .into_iter()
        .any(|argument| is_function(argument) && argument.node("body") == Some(scope.root))
}

impl<'a, 'v> Check<'a, 'v> {
    /// `writeInOpenTransaction`: the first write that goes through the transaction the publish runs inside.
    pub fn write_in_open_transaction<'s>(
        &mut self,
        publish: &Site<'v>,
        writes: &'s [Site<'v>],
    ) -> Option<&'s Site<'v>> {
        let scope = {
            let mut types = self.types.borrow_mut();
            held_scope(
                Some(&mut types),
                &mut self.held,
                ScopeKind::Transaction,
                publish.call,
                self.program,
            )?
        };
        let param = scope.param.filter(|param| param.is("Identifier"))?;
        let client = self.scopes.find_by_name(&param.name()?, param)?;
        if !is_surely_open(&scope, publish.call) {
            return None;
        }
        let uses_client = |call: Node<'v>| {
            client_uses(call)
                .into_iter()
                .any(|used| used.name().and_then(|name| self.scopes.find_by_name(&name, used)) == Some(client))
        };
        writes
            .iter()
            .find(|write| scope.calls.contains(&write.call) && uses_client(write.call))
    }

    /// `heldScope('transaction', write.call).closing`.
    fn closing(&mut self, write: Node<'v>) -> Option<Node<'v>> {
        let mut types = self.types.borrow_mut();
        let scope = held_scope(
            Some(&mut types),
            &mut self.held,
            ScopeKind::Transaction,
            write,
            self.program,
        )?;
        if runs_in_callback(&scope) {
            return scope
                .opener
                .parent()
                .filter(|parent| parent.is("AwaitExpression"))
                .map(|_| scope.opener);
        }
        let index = body_index(Some(&mut types), &mut self.held, ScopeKind::Transaction, scope.root);
        index
            .markers
            .iter()
            .find(|marker| {
                marker.role == Role::Ends && marker.call.start() >= scope.opener.end() && closes(marker, scope.opener)
            })
            .map(|marker| marker.call)
    }

    fn is_committed_before(&mut self, write: &Site<'v>, publish: &Site<'v>) -> bool {
        self.closing(write.call)
            .is_some_and(|closing| closing.end() <= publish.call.start())
    }

    pub fn publishes_after_commit(&mut self, publish: &Site<'v>, writes: &[Site<'v>], unit: Node<'v>) -> bool {
        if is_in_after_commit_hook(publish.call, unit) {
            return true;
        }
        for write in writes {
            if !self.is_committed_before(write, publish) {
                return false;
            }
        }
        true
    }
}
