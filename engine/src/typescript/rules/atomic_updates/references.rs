//! What `require-atomic-updates` asks of typescript-eslint's scope manager, answered from oxc's scopes on the view:
//! each identifier's reference with its `writeExpr`, the scope each variable and reference belongs to, and the
//! global variables ESLint declares.
use super::patterns::{binding_writes, last_write, reference_writes};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::{Semantic, SymbolId};
use std::collections::HashMap;

/// A variable: one oxc resolved a name to, or a global variable ESLint declares, by its name's place in `globals`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Var {
    Symbol(SymbolId),
    Global(u32),
}

/// The reference the rule's reference map holds for an identifier: the last one the scope manager made for it.
#[derive(Clone, Copy)]
pub struct Entry<'v> {
    pub var: Var,
    pub read: bool,
    /// `getWriteExpr(reference)`.
    pub write_expr: Option<Node<'v>>,
}

pub struct References<'a, 's> {
    pub scopes: &'s Scopes<'a, 's>,
    entries: HashMap<u32, Entry<'s>>,
    globals: Vec<String>,
}

const FUNCTIONS: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
];

/// `getWriteExpr`: the write's own expression, else the right side of an assignment the name is the object of.
fn write_expr_of<'v>(identifier: Node<'v>, written: Option<Node<'v>>) -> Option<Node<'v>> {
    if written.is_some() {
        return written;
    }
    let mut node = identifier;
    while let Some(parent) = node.parent() {
        if parent.is("AssignmentExpression") && parent.node("left") == Some(node) {
            return parent.node("right");
        }
        if !(parent.is("MemberExpression") && parent.node("object") == Some(node)) {
            break;
        }
        node = parent;
    }
    None
}

/// The function a node is in: the scope whose references `createReferenceMap` collects for it.
pub fn function_of(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| FUNCTIONS.contains(&ancestor.kind()))
}

/// The block of the `variableScope` of the scope a node is in: the function, class field initializer, static
/// block, namespace or program around it. A function's name belongs to the scope around the function.
pub fn variable_scope_of(node: Node) -> Option<Node> {
    let mut child = node;
    for parent in node.ancestors() {
        let kind = parent.kind();
        let owns = match kind {
            _ if FUNCTIONS.contains(&kind) => parent.node("id") != Some(child),
            "PropertyDefinition" | "AccessorProperty" => parent.node("value") == Some(child),
            "TSModuleDeclaration" => parent.node("body") == Some(child),
            "StaticBlock" | "Program" => true,
            _ => false,
        };
        if owns {
            return Some(if kind.ends_with("Property") || kind == "PropertyDefinition" {
                child
            } else {
                parent
            });
        }
        child = parent;
    }
    None
}

impl<'a, 's> References<'a, 's> {
    pub fn of(
        semantic: &'s Semantic<'a>,
        scopes: &'s Scopes<'a, 's>,
        view: &'s View,
        configured: &[String],
    ) -> References<'a, 's> {
        let mut entries = HashMap::new();
        for symbol in semantic.scoping().symbol_ids() {
            for reference in scopes.references(symbol) {
                if scopes.referenced(reference.identifier) != Some(symbol) {
                    continue;
                }
                let written = if reference.write {
                    last_write(&reference_writes(reference.identifier))
                } else {
                    None
                };
                let entry = Entry {
                    var: Var::Symbol(symbol),
                    read: reference.read || reference.as_type,
                    write_expr: write_expr_of(reference.identifier, written),
                };
                entries.insert(reference.identifier.index, entry);
            }
            for definition in scopes.defs(symbol) {
                if let Some(written) = last_write(&binding_writes(definition.name)) {
                    entries.insert(
                        definition.name.index,
                        Entry {
                            var: Var::Symbol(symbol),
                            read: false,
                            write_expr: Some(written),
                        },
                    );
                }
            }
        }
        let mut globals: Vec<String> = super::globals::BUILT_IN.iter().map(|name| name.to_string()).collect();
        globals.extend(configured.iter().cloned());
        let mut references = References {
            scopes,
            entries,
            globals,
        };
        references.add_globals(semantic, view);
        references
    }

    /// References oxc leaves unresolved to a name ESLint declares as a global variable.
    fn add_globals(&mut self, semantic: &'s Semantic<'a>, view: &'s View) {
        let mut identifiers: HashMap<u32, Node<'s>> = HashMap::new();
        for node in view.nodes().filter(|node| node.is("Identifier")) {
            identifiers.insert(node.start(), node);
        }
        let scoping = semantic.scoping();
        let nodes = semantic.nodes();
        for (name, ids) in scoping.root_unresolved_references() {
            let Some(at) = self.globals.iter().position(|global| global == name.as_str()) else {
                continue;
            };
            for id in ids {
                let reference = scoping.get_reference(*id);
                let start = oxc_span::GetSpan::span(&nodes.kind(reference.node_id())).start;
                let Some(identifier) = identifiers.get(&start).copied() else {
                    continue;
                };
                let written = if reference.is_write() {
                    last_write(&reference_writes(identifier))
                } else {
                    None
                };
                let entry = Entry {
                    var: Var::Global(at as u32),
                    read: reference.is_read(),
                    write_expr: write_expr_of(identifier, written),
                };
                self.entries.insert(identifier.index, entry);
            }
        }
    }

    pub fn entry(&self, identifier: Node) -> Option<Entry<'s>> {
        self.entries.get(&identifier.index).copied()
    }

    pub fn name(&self, var: Var) -> &str {
        match var {
            Var::Symbol(symbol) => self.scopes.name(symbol),
            Var::Global(at) => &self.globals[at as usize],
        }
    }

    /// The block of `variable.scope.variableScope`.
    pub fn variable_scope(&self, symbol: SymbolId) -> Option<Node<'s>> {
        match self.scopes.defs(symbol).first() {
            Some(definition) => variable_scope_of(definition.name),
            None => self.scopes.scope_of(symbol).and_then(|(_, block)| {
                std::iter::once(block).chain(block.ancestors()).find_map(|node| {
                    let owner = node.node("body").and_then(variable_scope_of);
                    (owner == Some(node) || node.is("Program")).then_some(node)
                })
            }),
        }
    }

    /// `isLocalVariableWithoutEscape`: every reference to the variable is made in the function that declares it, and
    /// a member access does not go through a parameter.
    pub fn is_local_without_escape(&self, var: Var, member_access: bool) -> bool {
        let Var::Symbol(symbol) = var else { return false };
        let definitions = self.scopes.defs(symbol);
        if member_access
            && definitions
                .iter()
                .any(|definition| definition.kind == DefKind::Parameter)
        {
            return false;
        }
        let home = self.variable_scope(symbol);
        let mut places: Vec<Node> = self
            .scopes
            .references_with_types(symbol)
            .into_iter()
            .map(|reference| reference.identifier)
            .collect();
        places.extend(
            definitions
                .iter()
                .filter(|definition| !binding_writes(definition.name).is_empty())
                .map(|definition| definition.name),
        );
        places.into_iter().all(|place| variable_scope_of(place) == home)
    }
}
