//! Where a regular expression goes once written: `extractExpressionReferences` and `getUsageOfPattern` of
//! eslint-plugin-regexp, and its type tracker.
pub mod types;

use super::source::values::string_if_constant;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

/// One place an expression's value reaches, as `ExpressionReference` names them.
#[derive(Clone, Copy)]
pub enum Ref<'v> {
    Unused,
    Member(Node<'v>, Node<'v>),
    Unknown,
    Destructuring(Node<'v>),
    Argument(Node<'v>, Node<'v>),
    Call,
    Exported,
    Iteration,
}

struct Walk<'s, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    variables: Vec<SymbolId>,
    functions: Vec<(u32, Vec<usize>)>,
    found: Vec<Ref<'v>>,
}

/// `extractExpressionReferences`.
pub fn references<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Vec<Ref<'v>> {
    let mut walk = Walk {
        scopes,
        variables: Vec::new(),
        functions: Vec::new(),
        found: Vec::new(),
    };
    walk.expression(node);
    walk.found
}

/// `findFunction`: the function a callee names, through constants that hold it.
fn find_function<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let mut target = identifier;
    let mut seen = Vec::new();
    loop {
        if seen.contains(&target.index) {
            return None;
        }
        seen.push(target.index);
        let symbol = scopes.declared_named(target)?;
        let mut definitions = scopes.defs(symbol);
        if definitions.len() != 1 {
            return None;
        }
        let definition = definitions.pop()?;
        if definition.node.is("FunctionDeclaration") {
            return Some(definition.node);
        }
        let constant = definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
        let init = definition
            .node
            .node("init")
            .filter(|_| definition.kind == DefKind::Variable && constant)?;
        match init.kind() {
            "FunctionExpression" | "ArrowFunctionExpression" => return Some(init),
            "Identifier" => target = init,
            _ => return None,
        }
    }
}

fn used_in_test(parent: Node, node: Node) -> bool {
    match parent.kind() {
        "IfStatement" | "ConditionalExpression" => parent.node("test") == Some(node),
        "LogicalExpression" => parent.text("operator").as_deref() == Some("&&") && parent.node("left") == Some(node),
        "UnaryExpression" => parent.text("operator").as_deref() == Some("!") && parent.node("argument") == Some(node),
        _ => false,
    }
}

impl<'v> Walk<'_, '_, 'v> {
    fn expression(&mut self, expression: Node<'v>) {
        let mut node = expression;
        let mut parent = node.parent();
        while let Some(wrapper) = parent.filter(|wrapper| {
            matches!(
                wrapper.kind(),
                "ChainExpression" | "TSNonNullExpression" | "TSAsExpression"
            )
        }) {
            node = wrapper;
            parent = node.parent();
        }
        let Some(parent) = parent.filter(|parent| !parent.is("ExpressionStatement")) else {
            return self.found.push(Ref::Unused);
        };
        let is = |key: &str| parent.node(key) == Some(node);
        match parent.kind() {
            "MemberExpression" if is("object") => self.found.push(Ref::Member(node, parent)),
            "AssignmentExpression" if is("right") && parent.text("operator").as_deref() == Some("=") => {
                if let Some(left) = parent.node("left") {
                    self.pattern(left);
                }
            }
            "VariableDeclarator" if is("init") => {
                if parent
                    .parent()
                    .and_then(|declaration| declaration.parent())
                    .is_some_and(|holder| holder.is("ExportNamedDeclaration"))
                {
                    self.found.push(Ref::Exported);
                }
                if let Some(id) = parent.node("id") {
                    self.pattern(id);
                }
            }
            "CallExpression" => match parent.nodes("arguments").iter().position(|argument| *argument == node) {
                Some(index) => {
                    let callee = parent.node("callee").filter(|callee| callee.is("Identifier"));
                    match callee.and_then(|callee| find_function(self.scopes, callee)) {
                        Some(function) => self.argument(function, index),
                        None => self.found.push(Ref::Argument(node, parent)),
                    }
                }
                None => self.found.push(Ref::Call),
            },
            "ExportSpecifier" | "ExportDefaultDeclaration" => self.found.push(Ref::Exported),
            "ForOfStatement" if is("right") => self.found.push(Ref::Iteration),
            "IfStatement" | "ConditionalExpression" | "LogicalExpression" | "UnaryExpression"
                if used_in_test(parent, node) => {}
            _ => self.found.push(Ref::Unknown),
        }
    }

    fn pattern(&mut self, pattern: Node<'v>) {
        let mut target = pattern;
        while target.is("AssignmentPattern") {
            let Some(left) = target.node("left") else { break };
            target = left;
        }
        match target.kind() {
            "Identifier" => self.variable(target),
            "ObjectPattern" | "ArrayPattern" => self.found.push(Ref::Destructuring(target)),
            _ => self.found.push(Ref::Unknown),
        }
    }

    fn variable(&mut self, identifier: Node<'v>) {
        let Some(symbol) = self.scopes.declared_named(identifier) else {
            return self.found.push(Ref::Unknown);
        };
        if self.variables.contains(&symbol) {
            return;
        }
        self.variables.push(symbol);
        let reads: Vec<Node> = self
            .scopes
            .references_with_types(symbol)
            .into_iter()
            .filter(|reference| reference.read || reference.as_type)
            .map(|reference| reference.identifier)
            .collect();
        if reads.is_empty() {
            return self.found.push(Ref::Unused);
        }
        for read in reads {
            if !read.is("JSXIdentifier") {
                self.expression(read);
            }
        }
    }

    fn argument(&mut self, function: Node<'v>, index: usize) {
        let done = match self.functions.iter_mut().find(|(at, _)| *at == function.index) {
            Some((_, indexes)) => indexes,
            None => {
                self.functions.push((function.index, Vec::new()));
                &mut self.functions.last_mut().expect("pushed").1
            }
        };
        if done.contains(&index) {
            return;
        }
        done.push(index);
        let params = function.nodes("params");
        let taken = &params[..params.len().min(index + 1)];
        match taken.get(index) {
            Some(param) if !taken.iter().any(|param| param.is("RestElement")) => self.pattern(*param),
            _ => self.found.push(Ref::Unknown),
        }
    }
}

/// `UsageOfPattern`: how the pattern of a regular expression is used.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Usage {
    Partial,
    Whole,
    Mixed,
    Unknown,
}

/// `getUsageOfPattern` of a `RegExp` call or literal.
pub fn usage_of_pattern<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Usage {
    let (mut partial, mut whole) = (false, false);
    for found in references(scopes, node) {
        let usages = match found {
            Ref::Member(_, member) => vec![of_name(member_name(scopes, member))],
            Ref::Destructuring(pattern) if pattern.is("ObjectPattern") => destructured(scopes, pattern),
            Ref::Destructuring(..) | Ref::Unused => Vec::new(),
            Ref::Argument(node, call) => {
                let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
                let first = call.nodes("arguments").first() == Some(&node);
                let name = callee.filter(|_| first).map(|callee| member_name(scopes, callee));
                match name {
                    Some(Some(name))
                        if matches!(
                            name.as_str(),
                            "match" | "matchAll" | "split" | "replace" | "replaceAll" | "search"
                        ) =>
                    {
                        vec![Some(Usage::Whole)]
                    }
                    _ => vec![Some(Usage::Unknown)],
                }
            }
            _ => vec![Some(Usage::Unknown)],
        };
        for usage in usages.into_iter().flatten() {
            match usage {
                Usage::Unknown => return Usage::Unknown,
                Usage::Partial => partial = true,
                _ => whole = true,
            }
        }
    }
    match (partial, whole) {
        (true, true) => Usage::Mixed,
        (true, false) => Usage::Partial,
        (false, true) => Usage::Whole,
        (false, false) => Usage::Unknown,
    }
}

fn member_name(scopes: &Scopes, member: Node) -> Option<String> {
    let property = member.node("property")?;
    if member.flag("computed") {
        string_if_constant(scopes, property)
    } else {
        property.name().map(|name| name.into_owned())
    }
}

/// `iterateUsageOfPatternForPropName`: `source` reads the pattern in part, the flag getters not at all.
fn of_name(name: Option<String>) -> Option<Usage> {
    match name.as_deref() {
        Some("source") => Some(Usage::Partial),
        Some("compile" | "dotAll" | "flags" | "global" | "ignoreCase" | "multiline" | "sticky" | "unicode") => None,
        _ => Some(Usage::Whole),
    }
}

fn destructured(scopes: &Scopes, pattern: Node) -> Vec<Option<Usage>> {
    let mut found = Vec::new();
    for property in pattern
        .nodes("properties")
        .into_iter()
        .filter(|property| !property.is("RestElement"))
    {
        let Some(key) = property.node("key") else { continue };
        let name = if property.flag("computed") {
            string_if_constant(scopes, key)
        } else if key.is("Identifier") {
            key.name().map(|name| name.into_owned())
        } else {
            super::source::values::string_literal(key)
                .or_else(|| crate::typescript::rules::support::static_value::static_string(scopes, key))
        };
        found.push(of_name(name));
    }
    found
}
