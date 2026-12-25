use super::shape::{Construction, Shapes, Value, children};
use crate::engine::source::parent;
use crate::java::helpers::{annotation_names, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::index::simple_name;
use crate::java::types::model::Type;
use crate::java::types::scope::enclosing_types;
use std::collections::BTreeMap;
use tree_sitter::Node;

const HARMLESS: [&str; 6] = [
    "Override",
    "Nonnull",
    "NonNull",
    "NotNull",
    "Nullable",
    "SuppressWarnings",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Everywhere,
    Package,
    File,
}

pub struct Converter {
    pub file: String,
    pub start: usize,
    pub owner: String,
    pub method: String,
    pub source: String,
    pub target: String,
    pub shape: &'static str,
    pub writes: BTreeMap<String, Value>,
    pub reach: Reach,
    pub is_static: bool,
    pub overrides: bool,
}

impl Converter {
    pub fn source_in(&self, site: &Construction) -> Option<String> {
        if site.shape != self.shape || site.writes.len() != self.writes.len() {
            return None;
        }
        site.roots
            .iter()
            .filter(|(_, held)| **held == self.source)
            .map(|(root, _)| root)
            .find_map(|root| {
                let same = self
                    .writes
                    .iter()
                    .all(|(slot, wanted)| match (site.writes.get(slot), wanted) {
                        (Some(Some(Value::Read { root: read, path })), Value::Read { path: held, .. }) => {
                            read == root && path == held
                        }
                        (Some(Some(held)), wanted) => held == wanted,
                        _ => false,
                    });
                same.then(|| root.clone())
            })
    }
}

fn types_around(node: Node) -> Vec<Node> {
    std::iter::successors(parent(node), |held| parent(*held))
        .filter(|held| {
            matches!(
                held.kind(),
                "class_declaration" | "interface_declaration" | "record_declaration" | "enum_declaration"
            )
        })
        .collect()
}

fn reach(method: Node) -> Reach {
    let around = types_around(method);
    let in_interface = parent(method).is_some_and(|body| body.kind() == "interface_body");
    if has_modifier(method, "private") || around.iter().any(|held| has_modifier(*held, "private")) {
        return Reach::File;
    }
    let open = has_modifier(method, "public") || in_interface;
    if open && around.iter().all(|held| has_modifier(*held, "public")) {
        Reach::Everywhere
    } else {
        Reach::Package
    }
}

impl Shapes<'_> {
    fn built<'t>(&self, method: Node<'t>) -> Option<Node<'t>> {
        let statements = children(self.field(method, "body")?);
        let (last, before) = statements.split_last()?;
        let returned = children(*last)
            .first()
            .copied()
            .filter(|_| last.kind() == "return_statement")?;
        let returned = unwrap(returned);
        let Some((first, rest)) = before.split_first() else {
            return Some(returned);
        };
        let declarator = self
            .field(*first, "declarator")
            .filter(|_| first.kind() == "local_variable_declaration")?;
        let variable = self.text(self.field(declarator, "name")?);
        let created = self
            .field(declarator, "value")
            .filter(|held| held.kind() == "object_creation_expression")?;
        let empty = self.field(created, "arguments")?.named_child_count() == 0;
        let only = rest.iter().all(|statement| {
            let call = children(*statement)
                .first()
                .copied()
                .filter(|held| held.kind() == "method_invocation");
            statement.kind() == "expression_statement"
                && call.is_some_and(|held| {
                    let object = self
                        .field(held, "object")
                        .is_some_and(|object| self.text(object) == variable);
                    object
                        && self
                            .field(held, "name")
                            .is_some_and(|name| self.text(name).starts_with("set"))
                })
        });
        (empty && only && self.text(returned) == variable).then_some(created)
    }

    fn plain(&self, method: Node) -> bool {
        let generic = self.field(method, "type_parameters").is_some();
        let marked = annotation_names(&self.unit.file, method)
            .iter()
            .any(|name| !HARMLESS.contains(&simple_name(name)));
        !generic && !marked
    }

    fn overrides(&self, method: Node) -> bool {
        if annotation_names(&self.unit.file, method)
            .iter()
            .any(|name| simple_name(name) == "Override")
        {
            return true;
        }
        let inherits = types_around(method).first().is_some_and(|held| {
            held.kind() == "interface_declaration"
                || self.field(*held, "superclass").is_some()
                || self.field(*held, "interfaces").is_some()
        });
        inherits && !has_modifier(method, "static") && !has_modifier(method, "private")
    }

    fn simple_class(&self, name: &str) -> bool {
        self.run
            .project
            .index
            .get(name)
            .is_some_and(|held| held.type_parameters.is_empty())
    }

    pub fn converter(&self, node: Node) -> Option<Converter> {
        if node.kind() != "method_declaration" || !self.plain(node) {
            return None;
        }
        let parameters = children(self.field(node, "parameters")?);
        let [parameter] = parameters[..] else { return None };
        let parameter = self.text(self.field(parameter, "name")?).to_string();
        let construction = self.construction(self.built(node)?)?;
        let source = construction.roots.get(&parameter)?.clone();
        let Type::Class(returns, _) = self.resolver.type_node(self.field(node, "type")?)? else {
            return None;
        };
        let mut writes = BTreeMap::new();
        let mut read = 0;
        for (slot, value) in construction.writes {
            let value = value?;
            if let Value::Read { root, .. } = &value {
                (*root == parameter).then_some(())?;
                read += 1;
            }
            writes.insert(slot, value);
        }
        let owner = enclosing_types(self.scope, node).into_iter().next()?;
        let local = owner
            .split(['.', '$'])
            .any(|part| part.starts_with(|c: char| c.is_ascii_digit()));
        let fits = returns == construction.target && source != returns;
        let concrete = self.simple_class(&source) && self.simple_class(&returns);
        (read >= 3 && fits && concrete && !local).then(|| Converter {
            file: self.unit.relative.clone(),
            start: construction.start,
            owner,
            method: self.text(node.child_by_field_name("name").unwrap_or(node)).to_string(),
            source,
            target: returns,
            shape: construction.shape,
            writes,
            reach: reach(node),
            is_static: has_modifier(node, "static"),
            overrides: self.overrides(node),
        })
    }
}
