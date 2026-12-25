//! is-immutable-type 5.0.4 (BSD-3-Clause) on type nodes: the members of a union paired with the nodes written for
//! them (`findUnionTypeNode`), the branches of a conditional type, and the default overrides that rate Map, Set,
//! Date, URL and URLSearchParams of the default library Mutable by the name they are written or printed with.
use super::Walker;
use super::shapes::{self, Data, NodeRef};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, type_flags};
use std::rc::Rc;

const OVERRIDDEN: [&str; 5] = ["Map", "Set", "Date", "URL", "URLSearchParams"];

/// `extractTypeName`: what `/^([^<]+)<.+>$/u` captures.
fn type_name_of(text: &str) -> Option<&str> {
    let (head, rest) = text.split_once('<')?;
    let inner = rest.strip_suffix('>')?;
    (!head.is_empty() && !inner.is_empty() && !inner.contains(['\n', '\r', '\u{2028}', '\u{2029}'])).then_some(head)
}

fn node_of(handle: &str) -> Option<NodeRef> {
    let (index, _, path) = parse_handle(handle)?;
    Some(NodeRef {
        path: Rc::from(path),
        index,
    })
}

impl Walker<'_> {
    fn handle(&mut self, node: &NodeRef) -> Option<String> {
        Some(self.table(node)?.handle(node.index, &node.path))
    }

    fn type_of_node(&mut self, node: &NodeRef) -> Option<Type> {
        let handle = self.handle(node)?;
        self.types.type_from_node(&handle)
    }

    /// `findUnionTypeNode`: a union node through parentheses and aliases named by a type reference.
    fn union_node(&mut self, node: &NodeRef) -> Option<NodeRef> {
        match self.node_kind(node) {
            kind::UNION_TYPE => Some(node.clone()),
            kind::PARENTHESIZED_TYPE => self.child(node, "type").and_then(|inner| self.union_node(&inner)),
            kind::TYPE_REFERENCE => {
                let name = self.child(node, "typeName")?;
                let name = if self.node_kind(&name) == kind::QUALIFIED_NAME {
                    self.child(&name, "right")?
                } else {
                    name
                };
                let handle = self.handle(&name)?;
                let found = self.types.session.symbol_at(&handle);
                let symbol = self.types.answered(found.map(Some)).flatten()?;
                for declaration in &symbol.declarations {
                    let Some(declared) = node_of(declaration)
                        .filter(|declared| self.node_kind(declared) == kind::TYPE_ALIAS_DECLARATION)
                    else {
                        continue;
                    };
                    if let Some(nested) = self
                        .child(&declared, "type")
                        .and_then(|aliased| self.union_node(&aliased))
                    {
                        return Some(nested);
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// The members of a union node, as `[...unionTypeNode.types]`.
    fn listed_types(&mut self, node: &NodeRef) -> Vec<NodeRef> {
        let Some(table) = self.table(node) else {
            return Vec::new();
        };
        table
            .listed(node.index, "types")
            .into_iter()
            .map(|index| NodeRef {
                path: Rc::clone(&node.path),
                index,
            })
            .collect()
    }

    /// The conditional type node a conditional type was declared with: the node it was written as, or the type
    /// of its alias, when that node's check and extends types are the root's.
    fn conditional_node(&mut self, data: &Data) -> Option<NodeRef> {
        let (check, extends) = self.types.conditional_root(&data.kind)?;
        let mut candidates: Vec<NodeRef> = data.node.iter().cloned().collect();
        if let Some(alias) = self.types.alias_symbol(&data.kind) {
            candidates.extend(
                alias
                    .declarations
                    .iter()
                    .filter_map(|declaration| node_of(declaration))
                    .filter_map(|declared| self.child(&declared, "type")),
            );
        }
        for mut candidate in candidates {
            while self.node_kind(&candidate) == kind::PARENTHESIZED_TYPE {
                let Some(inner) = self.child(&candidate, "type") else {
                    break;
                };
                candidate = inner;
            }
            if self.node_kind(&candidate) != kind::CONDITIONAL_TYPE {
                continue;
            }
            let written_check = self
                .child(&candidate, "checkType")
                .and_then(|node| self.type_of_node(&node));
            let written_extends = self
                .child(&candidate, "extendsType")
                .and_then(|node| self.type_of_node(&node));
            if written_check.is_some_and(|written| written.id == check.id)
                && written_extends.is_some_and(|written| written.id == extends.id)
            {
                return Some(candidate);
            }
        }
        None
    }

    /// The alias name, the written or printed text, the name before its type arguments and, for the library's
    /// own matcher, the symbol's name.
    fn override_names(&mut self, data: &Data) -> Vec<String> {
        let kind = &data.kind;
        let generic = if kind.flags & type_flags::OBJECT != 0 && kind.target.is_some() {
            self.types.target(kind)
        } else {
            None
        };
        let named = generic.as_ref().unwrap_or(kind).clone();
        let mut names = Vec::new();
        match &data.node {
            None => names.extend(self.types.alias_symbol(&named).map(|alias| alias.name)),
            Some(node) => {
                let table = self.table(node);
                let parent = table.as_ref().and_then(|table| {
                    table
                        .parent(node.index)
                        .filter(|parent| table.kind(*parent) == kind::TYPE_ALIAS_DECLARATION)
                });
                if let (Some(table), Some(parent)) = (&table, parent) {
                    names.extend(
                        table
                            .child(parent, "name")
                            .map(|name| table.node_text(name).to_string()),
                    );
                }
            }
        }
        let text = match &data.node {
            None => self.types.override_text(kind),
            Some(node) => self
                .table(node)
                .map(|table| table.node_text(node.index).to_string())
                .unwrap_or_default(),
        };
        names.extend(type_name_of(&text).map(str::to_string));
        names.push(text);
        if self.library {
            names.extend(
                self.types
                    .symbol(&named)
                    .map(|symbol| symbol.name.clone())
                    .filter(|name| !name.starts_with("__")),
            );
        }
        names
    }

    /// `from: "lib"` of ts-declaration-location: no declarations, or one in a default library file.
    fn is_from_library(&mut self, kind: &Type) -> bool {
        let declarations = self
            .types
            .symbol(kind)
            .map(|symbol| symbol.declarations.clone())
            .unwrap_or_default();
        declarations.is_empty()
            || declarations
                .iter()
                .any(|declaration| self.types.file_kind(declaration).default_library)
    }

    /// Whether one of the default overrides matches the type.
    pub fn is_overridden(&mut self, data: &Data) -> bool {
        if super::shapes::is_error_type(&data.kind) || !self.is_from_library(&data.kind) {
            return false;
        }
        self.override_names(data)
            .iter()
            .any(|name| OVERRIDDEN.contains(&name.as_str()))
    }
}

/// `handleTypeUnion`.
pub fn union(walker: &mut Walker, state: usize, data: &Data) {
    let union_node = data.node.as_ref().and_then(|node| walker.union_node(node));
    let mut remaining = union_node.map(|node| walker.listed_types(&node));
    let mut children = Vec::new();
    for member in walker.types.parts(&data.kind).to_vec() {
        let mut written = None;
        if let Some(nodes) = remaining.as_mut() {
            let mut found = None;
            for (position, node) in nodes.iter().enumerate() {
                if walker
                    .type_of_node(&node.clone())
                    .is_some_and(|written| written.id == member.id)
                {
                    found = Some(position);
                    break;
                }
            }
            written = found.map(|position| nodes.remove(position));
        }
        let Some(member) = shapes::data(walker, member, written) else {
            return;
        };
        children.push(walker.task(member));
    }
    walker.push_reduced(state, children, false);
}

/// `handleTypeConditional`: the true and false branches as written, typed from their nodes.
pub fn conditional(walker: &mut Walker, state: usize, data: &Data) {
    let Some(root) = walker.conditional_node(data) else {
        walker.types.refuse("the node of a conditional type was not found");
        return;
    };
    let mut children = Vec::new();
    for branch in ["trueType", "falseType"] {
        let Some(node) = walker.child(&root, branch) else {
            return;
        };
        let Some(kind) = walker.type_of_node(&node) else {
            walker.types.refuse("a conditional branch has no type");
            return;
        };
        let Some(branch) = shapes::data(walker, kind, Some(node)) else {
            return;
        };
        children.push(walker.task(branch));
    }
    walker.push_reduced(state, children, false);
}
