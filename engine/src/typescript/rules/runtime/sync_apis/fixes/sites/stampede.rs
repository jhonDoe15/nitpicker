//! `isStampede` (`stampede-guard.mts`): the function tests shared state before the call and fills it after, so a
//! pause at the call would let several runs through the test.
use crate::typescript::rules::loop_repeats::followed::last_rows::member_root;
use crate::typescript::rules::support::nodes::{holds, is_called, name_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const SHARED_INITIALIZERS: &[&str] = &["NewExpression", "ObjectExpression", "ArrayExpression"];
const STATE_READERS: &[&str] = &["has", "get", "set", "add", "delete"];
const STATE_WRITERS: &[&str] = &["set", "add"];

struct Site<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    call: Node<'v>,
    function: Node<'v>,
}

impl<'v> Site<'_, '_, 'v> {
    fn is_outside(&self, symbol: SymbolId) -> bool {
        self.scopes
            .scope_of(symbol)
            .is_none_or(|(_, block)| !holds(self.function, block))
    }

    fn is_shared_state(&self, symbol: SymbolId) -> bool {
        let definitions = self.scopes.defs(symbol);
        let Some(declarator) = definitions
            .first()
            .filter(|definition| definition.kind == DefKind::Variable)
            .map(|definition| definition.node)
        else {
            return false;
        };
        let constant = declarator
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
        !constant
            || declarator
                .node("init")
                .is_some_and(|init| SHARED_INITIALIZERS.contains(&init.kind()))
    }

    /// `usesOuterReceiver`: the name of a value from outside, that one of the methods is called on.
    fn is_outer_receiver(&self, node: Node<'v>, methods: &[&str]) -> bool {
        let member = node.parent().filter(|member| {
            member.is("MemberExpression") && member.node("object") == Some(node) && !member.flag("computed")
        });
        let called = member.is_some_and(|member| {
            is_called(member)
                && name_of(member.node("property")).is_some_and(|method| methods.contains(&method.as_str()))
        });
        node.is("Identifier")
            && called
            && self
                .scopes
                .variable_named(node)
                .is_some_and(|symbol| self.is_outside(symbol))
    }

    fn shares_state(&self, node: Node<'v>) -> bool {
        let root = member_root(node);
        root.is("ThisExpression")
            || (root.is("Identifier")
                && self
                    .scopes
                    .variable_named(root)
                    .is_some_and(|symbol| self.is_outside(symbol) && self.is_shared_state(symbol)))
    }

    fn guards_on_shared_state(&self, test: Node<'v>) -> bool {
        let mut pending = vec![test];
        while let Some(node) = pending.pop() {
            let value = node.is("Identifier") || node.is("ThisExpression");
            if value && (self.is_outer_receiver(node, STATE_READERS) || self.shares_state(node)) {
                return true;
            }
            if node == test || !node.kind().contains("Function") {
                pending.extend(node.children());
            }
        }
        false
    }

    /// `readsThenWritesAround`: a variable from outside is read before the call and written after it.
    fn reads_then_writes_around(&self) -> bool {
        let names = self.function.subtree().filter(|node| node.is("Identifier"));
        let symbols: HashSet<SymbolId> = names.filter_map(|name| self.scopes.referenced(name)).collect();
        symbols
            .into_iter()
            .filter(|symbol| self.is_outside(*symbol))
            .any(|symbol| {
                let references = self.scopes.references_with_types(symbol);
                let mut inside = references
                    .iter()
                    .filter(|reference| holds(self.function, reference.identifier));
                let read = inside.clone().any(|reference| {
                    (reference.read || reference.as_type) && reference.identifier.end() <= self.call.start()
                });
                read && inside.any(|reference| reference.write && reference.identifier.start() >= self.call.end())
            })
    }

    fn assigns_to_shared_state(&self, owner: Node<'v>) -> bool {
        owner.is("AssignmentExpression")
            && owner.node("right").is_some_and(|right| holds(right, self.call))
            && owner.node("left").is_some_and(|left| self.shares_state(left))
    }

    fn stores_into_outer_state(&self, owner: Node<'v>) -> bool {
        let given = owner.is("CallExpression")
            && owner
                .nodes("arguments")
                .iter()
                .any(|argument| holds(*argument, self.call));
        let receiver = owner
            .node("callee")
            .filter(|callee| given && callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object"));
        receiver.is_some_and(|receiver| self.is_outer_receiver(receiver, STATE_WRITERS))
    }

    fn guard_test(&self, owner: Node<'v>) -> Option<Node<'v>> {
        let test = match owner.kind() {
            "IfStatement" | "ConditionalExpression" => owner.node("test"),
            "LogicalExpression" => owner.node("left"),
            _ => None,
        };
        test.filter(|test| !holds(*test, self.call))
    }
}

pub fn is_stampede<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>, function: Node<'v>) -> bool {
    let site = Site { scopes, call, function };
    site.reads_then_writes_around()
        || call
            .ancestors()
            .take_while(|ancestor| *ancestor != function)
            .any(|owner| {
                site.assigns_to_shared_state(owner)
                    || site.stores_into_outer_state(owner)
                    || site
                        .guard_test(owner)
                        .is_some_and(|test| site.guards_on_shared_state(test))
            })
}
