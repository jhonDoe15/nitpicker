//! `isStableKnownHookValue` and `isFunctionWithoutCapturedValues` of `ExhaustiveDeps.ts`, with the side tables the
//! first one fills: the `setState` call sites, the state variables and the `useEffectEvent` functions.
use super::variables::{Var, VarKey, Variables};
use crate::typescript::rules::react_hooks::scopes::{Kind, Scope};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::{HashMap, HashSet};

/// What the rule remembers across the hooks of a file.
#[derive(Default)]
pub struct Known<'v> {
    /// Each use of a `setState` function, with the state name its array pattern declares first (`None` for a hole).
    pub set_state_sites: HashMap<u32, Option<Node<'v>>>,
    pub state_variables: HashSet<u32>,
    pub effect_events: HashSet<u32>,
    stable: HashMap<VarKey, bool>,
    captures: HashMap<VarKey, bool>,
}

/// The scopes between a callback and the function around it, and that function's scope.
pub struct Pure<'v> {
    pub scopes: Vec<Scope<'v>>,
    pub component: Scope<'v>,
}

impl Pure<'_> {
    pub fn has(&self, scope: Scope) -> bool {
        self.scopes.iter().any(|pure| pure.key() == scope.key())
    }
}

fn unwrap_as(mut node: Node) -> Node {
    while node.is("TSAsExpression") || node.is("AsExpression") {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// A `const` initialized to a string, number or `null` literal.
fn constant_literal(declaration: Node, init: Node) -> bool {
    let constant = declaration.text("kind").as_deref() == Some("const");
    let value = matches!(init.get("value"), Value::Text(..) | Value::Number(_)) || init.is_null_value();
    constant && init.is("Literal") && value && !init.has("bigint")
}

impl<'v> Known<'v> {
    fn record_setter(&mut self, var: &Var<'v>, state: Option<Node<'v>>) -> bool {
        let mut writes = 0;
        for reference in &var.references {
            if reference.write {
                writes += 1;
            }
            if writes > 1 {
                return false;
            }
            self.set_state_sites.insert(reference.identifier.index, state);
        }
        true
    }

    /// `isStableKnownHookValue`, once per variable.
    pub fn stable(&mut self, variables: &Variables<'_, '_, 'v>, key: VarKey) -> bool {
        if let Some(found) = self.stable.get(&key) {
            return *found;
        }
        let var = variables.var(key);
        let found = self.decide(&var);
        self.stable.insert(key, found);
        found
    }

    fn decide(&mut self, var: &Var<'v>) -> bool {
        let Some(def) = var.defs.first() else { return false };
        let declarator = def.node;
        if !declarator.is("VariableDeclarator") {
            return false;
        }
        let Some(init) = declarator.node("init").map(unwrap_as) else {
            return false;
        };
        let Some(declaration) = declarator.parent() else {
            return false;
        };
        if constant_literal(declaration, init) {
            return true;
        }
        if !init.is("CallExpression") {
            return false;
        }
        let Some(mut callee) = init.node("callee") else {
            return false;
        };
        let react = callee.is("MemberExpression")
            && callee.node("object").and_then(|object| object.name()).as_deref() == Some("React")
            && !callee.flag("computed");
        if let Some(property) = callee.node("property").filter(|_| react) {
            callee = property;
        }
        if !callee.is("Identifier") {
            return false;
        }
        let Some(id) = declarator.node("id") else { return false };
        let first = var.defs.first().map(|def| def.name);
        let pair = id.is("ArrayPattern") && id.list("elements").len() == 2;
        let element = |at: usize| id.list("elements").get(at).copied().flatten();
        match callee.name().as_deref().unwrap_or_default() {
            "useRef" => id.is("Identifier"),
            "useEffectEvent" if id.is("Identifier") => {
                self.effect_events
                    .extend(var.references.iter().map(|reference| reference.identifier.index));
                true
            }
            name @ ("useState" | "useReducer" | "useActionState") if pair => {
                if element(1).is_some() && element(1) == first {
                    return name != "useState" || self.record_setter(var, element(0));
                }
                if element(0).is_some() && element(0) == first && name == "useState" {
                    self.state_variables
                        .extend(var.references.iter().map(|reference| reference.identifier.index));
                }
                false
            }
            "useTransition" => pair && element(1).is_some() && element(1) == first,
            _ => false,
        }
    }

    /// `isFunctionWithoutCapturedValues`, once per variable, against the scopes of the first hook that asked.
    pub fn without_captures(&mut self, variables: &Variables<'_, '_, 'v>, key: VarKey, pure: &Pure<'v>) -> bool {
        if let Some(found) = self.captures.get(&key) {
            return *found;
        }
        let found = self.captures_nothing(variables, key, pure);
        self.captures.insert(key, found);
        found
    }

    fn function_scope(variables: &Variables<'_, '_, 'v>, node: Node<'v>, pure: &Pure<'v>) -> Option<Scope<'v>> {
        let block = match node.kind() {
            "FunctionDeclaration" => node,
            "VariableDeclarator" => node.node("init")?,
            _ => return None,
        };
        let kind = match block.kind() {
            "FunctionDeclaration" | "ArrowFunctionExpression" => Kind::Function,
            "FunctionExpression" if block.node("id").is_some() => Kind::FunctionExpressionName,
            "FunctionExpression" => Kind::Function,
            "ClassExpression" => Kind::Class,
            _ => return None,
        };
        let scope = Scope { kind, block };
        variables
            .tree
            .upper(scope)
            .filter(|upper| upper.key() == pure.component.key())
            .map(|_| scope)
    }

    fn captures_nothing(&mut self, variables: &Variables<'_, '_, 'v>, key: VarKey, pure: &Pure<'v>) -> bool {
        let var = variables.var(key);
        let Some(def) = var.defs.first() else { return false };
        if def.node.node("id").is_none() {
            return false;
        }
        let Some(scope) = Self::function_scope(variables, def.node, pure) else {
            return false;
        };
        for identifier in scope
            .block
            .subtree()
            .filter(|node| node.is("Identifier") || node.is("JSXIdentifier"))
        {
            if !variables.is_reference(identifier) || !variables.within(variables.tree.scope_of(identifier), scope) {
                continue;
            }
            let Some(resolved) = variables.resolve(identifier) else {
                continue;
            };
            let outer = variables.var(resolved).scope;
            if !variables.within(outer, scope) && pure.has(outer) && !self.stable(variables, resolved) {
                return false;
            }
        }
        true
    }
}
