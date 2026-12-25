//! The first half of `visitFunctionWithDependencies`: the scopes around the callback, the dependencies its
//! references make (`gatherDependenciesRecursively`), refs read in an effect cleanup, assignments that will be
//! lost, and a `setState` call in an effect without a dependency list.
use super::stable::Pure;
use super::variables::{Ref, VarKey};
use super::{Call, Lint, Thrown};
use crate::typescript::rules::react_hooks::scopes::{Kind, Scope};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;
use std::cmp::Reverse;
use std::collections::HashMap;

const ASYNC: &str = "Effect callbacks are synchronous to prevent race conditions. Put the async function inside:\n\nuseEffect(() => {\n  async function fetchData() {\n    // You can await here\n    const response = await MyAPI.getData(someId);\n    // ...\n  }\n  fetchData();\n}, [someId]); // Or [] if effect doesn't need props or state\n\nLearn more about data fetching with Hooks: https://react.dev/link/hooks-data-fetching";

pub struct Dependency<'s> {
    pub stable: bool,
    pub references: Vec<(Ref<'s>, VarKey)>,
}

/// What the callback of one hook call depends on.
pub struct Hook<'s> {
    pub node: Node<'s>,
    pub scope: Scope<'s>,
    pub pure: Pure<'s>,
    pub dependencies: Vec<(String, Dependency<'s>)>,
    pub optional_chains: HashMap<String, bool>,
    pub stable: Vec<String>,
}

impl<'s> Hook<'s> {
    pub fn dependency(&self, key: &str) -> Option<&Dependency<'s>> {
        self.dependencies
            .iter()
            .find(|(found, _)| found == key)
            .map(|(_, dependency)| dependency)
    }
}

fn is_member(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("MemberExpression") || node.is("OptionalMemberExpression"))
}

/// `getDependency`.
fn dependency_of(node: Node) -> Node {
    let parent = node.parent();
    if let Some(parent) = parent.filter(|parent| is_member(Some(*parent)) && parent.node("object") == Some(node)) {
        let property = parent.node("property");
        let has_name = property.is_some_and(|property| property.name().is_some());
        let called = parent.parent().is_some_and(|call| {
            (call.is("CallExpression") || call.is("OptionalCallExpression")) && call.node("callee") == Some(parent)
        });
        if has_name && !is_identifier(property, "current") && !parent.flag("computed") && !called {
            return dependency_of(parent);
        }
    }
    match parent {
        Some(parent)
            if node.is("MemberExpression")
                && parent.is("AssignmentExpression")
                && parent.node("left") == Some(node) =>
        {
            node.node("object").unwrap_or(node)
        }
        _ => node,
    }
}

fn mark(node: Node, chains: &mut Option<&mut HashMap<String, bool>>, result: &str) {
    if let Some(chains) = chains {
        if node.flag("optional") {
            chains.entry(result.to_string()).or_insert(true);
        } else {
            chains.insert(result.to_string(), false);
        }
    }
}

/// `analyzePropertyChain`.
pub fn chain(node: Node, mut chains: Option<&mut HashMap<String, bool>>) -> Result<String, Thrown> {
    let member =
        |node: Node| (node.is("MemberExpression") || node.is("OptionalMemberExpression")) && !node.flag("computed");
    if node.is("Identifier") || node.is("JSXIdentifier") {
        let result = node.name().map(|name| name.to_string()).unwrap_or_default();
        if let Some(chains) = chains {
            chains.insert(result.clone(), false);
        }
        return Ok(result);
    }
    let expression = match node.kind() {
        _ if member(node) => node,
        "ChainExpression" => node.node("expression").ok_or(Thrown::Crash)?,
        _ => return Err(Thrown::Unsupported),
    };
    if expression.is("CallExpression") {
        return Err(Thrown::Unsupported);
    }
    let object = chain(expression.node("object").ok_or(Thrown::Crash)?, chains.as_deref_mut())?;
    let property = chain(expression.node("property").ok_or(Thrown::Crash)?, None)?;
    let result = format!("{object}.{property}");
    mark(expression, &mut chains, &result);
    Ok(result)
}

/// The order `gatherDependenciesRecursively` visits scopes in: outer scopes first, then by where they open.
fn order(scope: Scope) -> (u32, Reverse<u32>, u8) {
    let rank = match scope.kind {
        Kind::ClassFieldInitializer => 0,
        Kind::FunctionExpressionName => 1,
        _ => 2,
    };
    (scope.block.start(), Reverse(scope.block.end()), rank)
}

impl<'s> Lint<'_, '_, 's> {
    /// `scopeManager.acquire(node)`: a named function expression's name scope, else the function's own.
    fn acquire(node: Node<'s>) -> Scope<'s> {
        let named = node.is("FunctionExpression") && node.node("id").is_some();
        Scope {
            kind: if named {
                Kind::FunctionExpressionName
            } else {
                Kind::Function
            },
            block: node,
        }
    }

    fn pure_scopes(&self, scope: Scope<'s>) -> Option<Pure<'s>> {
        let mut scopes = Vec::new();
        let mut current = self.variables.tree.upper(scope);
        while let Some(found) = current {
            scopes.push(found);
            if found.kind == Kind::Function {
                return Some(Pure {
                    scopes,
                    component: found,
                });
            }
            current = self.variables.tree.upper(found);
        }
        None
    }

    /// The references read from the callback's scopes, in the order the plugin walks them.
    fn references(&self, node: Node<'s>, scope: Scope<'s>) -> Vec<(Ref<'s>, VarKey)> {
        let variables = &self.variables;
        let mut found = Vec::new();
        for identifier in node
            .subtree()
            .filter(|node| node.is("Identifier") || node.is("JSXIdentifier"))
        {
            if !variables.is_reference(identifier) || !variables.within(variables.tree.scope_of(identifier), scope) {
                continue;
            }
            let Some(key) = variables.resolve(identifier) else {
                continue;
            };
            let var = variables.var(key);
            found.extend(
                var.references
                    .iter()
                    .filter(|reference| reference.identifier == identifier)
                    .map(|reference| (*reference, key)),
            );
        }
        found.sort_by_key(|(reference, _)| (order(reference.from), reference.identifier.start()));
        found
    }

    fn inside_cleanup(&self, reference: &Ref<'s>, node: Node<'s>) -> bool {
        let mut current = Some(reference.from);
        let mut returned = false;
        while let Some(scope) = current.filter(|scope| scope.block != node) {
            if scope.kind == Kind::Function {
                returned = scope.block.parent().is_some_and(|parent| parent.is("ReturnStatement"));
            }
            current = self.variables.tree.upper(scope);
        }
        returned
    }

    /// `visitFunctionWithDependencies`.
    pub fn visit_function(&mut self, node: Node<'s>, call: &Call<'s>) -> Result<(), Thrown> {
        if call.effect && node.flag("async") {
            self.report(node, ASYNC.to_string());
        }
        let scope = Self::acquire(node);
        let Some(pure) = self.pure_scopes(scope) else {
            return Ok(());
        };
        let mut hook = Hook {
            node,
            scope,
            pure,
            dependencies: Vec::new(),
            optional_chains: HashMap::new(),
            stable: Vec::new(),
        };
        let mut cleanups: Vec<(String, Ref<'s>, VarKey, Node<'s>)> = Vec::new();
        for (reference, key) in self.references(node, scope) {
            let var = self.variables.var(key);
            if !hook.pure.has(var.scope) {
                continue;
            }
            let found = dependency_of(reference.identifier);
            let dependency = chain(found, Some(&mut hook.optional_chains))?;
            let parent = found.parent();
            let current = parent.filter(|parent| {
                is_member(Some(*parent))
                    && !parent.flag("computed")
                    && is_identifier(parent.node("property"), "current")
            });
            if call.effect && found.is("Identifier") && current.is_some() && self.inside_cleanup(&reference, node) {
                match cleanups.iter_mut().find(|(seen, ..)| *seen == dependency) {
                    Some(entry) => *entry = (dependency.clone(), reference, key, found),
                    None => cleanups.push((dependency.clone(), reference, key, found)),
                }
            }
            if parent.is_some_and(|parent| {
                parent.is("TSTypeQuery") || parent.is("TSTypeReference") || parent.is("GenericTypeAnnotation")
            }) {
                continue;
            }
            let Some(def) = var.defs.first() else { continue };
            if def.node.node("init").is_some() && def.node.node("init") == node.parent() {
                continue;
            }
            if def.node.is("TSTypeParameter") {
                continue;
            }
            match hook.dependencies.iter_mut().find(|(seen, _)| *seen == dependency) {
                Some((_, entry)) => entry.references.push((reference, key)),
                None => {
                    let stable = self.known.stable(&self.variables, key)
                        || self.known.without_captures(&self.variables, key, &hook.pure);
                    hook.dependencies.push((
                        dependency,
                        Dependency {
                            stable,
                            references: vec![(reference, key)],
                        },
                    ));
                }
            }
        }
        for (dependency, _, key, found) in cleanups {
            let assigned = self.variables.var(key).references.iter().any(|reference| {
                let parent = reference
                    .identifier
                    .parent()
                    .filter(|parent| parent.is("MemberExpression") && !parent.flag("computed"));
                let assignment = parent
                    .and_then(|parent| parent.parent())
                    .filter(|outer| outer.is("AssignmentExpression"));
                parent.is_some_and(|parent| {
                    is_identifier(parent.node("property"), "current")
                        && assignment.is_some_and(|outer| outer.node("left") == Some(parent))
                })
            });
            if assigned {
                continue;
            }
            let property = found
                .parent()
                .and_then(|parent| parent.node("property"))
                .ok_or(Thrown::Crash)?;
            let message = format!(
                "The ref value '{dependency}.current' will likely have changed by the time this effect cleanup function runs. If this ref points to a node rendered by React, copy '{dependency}.current' to a variable inside the effect, and use that variable in the cleanup function."
            );
            self.report(property, message);
        }
        let mut stale: Vec<String> = Vec::new();
        let hook_text = self.text(call.hook);
        for (key, dependency) in &hook.dependencies {
            if dependency.stable {
                hook.stable.push(key.clone());
            }
            for (reference, _) in &dependency.references {
                let Some(written) = reference.write_expr.filter(|_| !stale.contains(key)) else {
                    continue;
                };
                stale.push(key.clone());
                let message = format!(
                    "Assignments to the '{key}' variable from inside React Hook {hook_text} will be lost after each render. To preserve the value over time, store it in a useRef Hook and keep the mutable value in the '.current' property. Otherwise, you can move this variable directly inside {hook_text}."
                );
                self.report(written, message);
            }
        }
        if !stale.is_empty() {
            return Ok(());
        }
        match call.declared {
            Some(declared) => self.check_declared(&hook, call, declared),
            None => {
                self.set_state_without_deps(&hook, call);
                Ok(())
            }
        }
    }

    fn set_state_without_deps(&mut self, hook: &Hook<'s>, call: &Call<'s>) {
        let called = hook.dependencies.iter().find(|(_, dependency)| {
            dependency.references.iter().any(|(reference, _)| {
                if !self.known.set_state_sites.contains_key(&reference.identifier.index) {
                    return false;
                }
                let mut scope = Some(reference.from);
                while let Some(found) = scope.filter(|found| found.kind != Kind::Function) {
                    scope = self.variables.tree.upper(found);
                }
                scope.is_some_and(|scope| scope.block == hook.node)
            })
        });
        let Some((key, _)) = called else { return };
        let suggested = super::recommend::collect(hook, &[], &[], true).suggested.join(", ");
        let name = &call.name;
        let message = format!(
            "React Hook {name} contains a call to '{key}'. Without a list of dependencies, this can lead to an infinite chain of updates. To fix this, pass [{suggested}] as a second argument to the {name} Hook."
        );
        let edit = Edit::insert(hook.node.end(), format!(", [{suggested}]"));
        self.suggest(
            call.hook,
            message,
            format!("Add dependencies array: [{suggested}]"),
            vec![edit],
        );
    }
}
