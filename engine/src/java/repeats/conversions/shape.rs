use super::super::{Run, Unit};
use crate::engine::source::parent;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::BTreeMap;
use tree_sitter::Node;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Value {
    Fixed(String),
    Read { root: String, path: String },
}

type Writes = BTreeMap<String, Option<Value>>;

pub struct Construction {
    pub file: String,
    pub start: usize,
    pub line: usize,
    pub column: usize,
    pub target: String,
    pub shape: &'static str,
    pub writes: Writes,
    pub roots: BTreeMap<String, String>,
}

pub struct Shapes<'r> {
    pub run: &'r Run,
    pub unit: &'r Unit,
    pub scope: &'r FileScope,
    pub resolver: Resolver<'r>,
}

pub fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .collect()
}

impl<'r> Shapes<'r> {
    pub fn text(&self, node: Node) -> &'r str {
        self.unit.file.text_of(node)
    }

    pub fn field<'t>(&self, node: Node<'t>, name: &str) -> Option<Node<'t>> {
        node.child_by_field_name(name)
    }

    pub fn class(&self, node: Node) -> Option<String> {
        match self.resolver.type_of(node)? {
            Type::Class(name, _) => self.run.usable(&name).then_some(name),
            _ => None,
        }
    }

    fn named_class(&self, node: Node) -> Option<String> {
        let value = self.resolver.type_of(node);
        let name = value
            .is_none()
            .then(|| self.resolver.class_name(node, self.text(node)))
            .flatten()?;
        self.run.usable(&name).then_some(name)
    }

    fn getter(&self, name: &str) -> bool {
        ["get", "is"].iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_uppercase()))
        })
    }

    fn read<'t>(&self, node: Node<'t>) -> Option<(Node<'t>, String)> {
        match node.kind() {
            "identifier" => Some((node, String::new())),
            "method_invocation" => {
                let arguments = self.field(node, "arguments")?;
                let (root, path) = self.read(self.field(node, "object")?)?;
                let name = self.text(self.field(node, "name")?);
                let plain = arguments.named_child_count() == 0 && self.getter(name);
                plain.then(|| (root, format!("{path}.{name}()")))
            }
            "field_access" => {
                let (root, path) = self.read(self.field(node, "object")?)?;
                Some((root, format!("{path}.{}", self.text(self.field(node, "field")?))))
            }
            _ => None,
        }
    }

    fn value(&self, node: Node, roots: &mut BTreeMap<String, String>) -> Option<Value> {
        let node = unwrap(node);
        let literal = node.kind().ends_with("_literal") || matches!(node.kind(), "true" | "false");
        if literal {
            return Some(Value::Fixed(self.text(node).to_string()));
        }
        if node.kind() == "field_access"
            && let Some(owner) = self.class(node)
        {
            let name = self.text(self.field(node, "field")?);
            if self.run.constants.contains(&format!("{owner}.{name}")) {
                return Some(Value::Fixed(format!("{owner}.{name}")));
            }
        }
        let (root, path) = self.read(node)?;
        let held = self.class(root)?;
        let name = self.text(root).to_string();
        (!path.is_empty()).then(|| {
            roots.insert(name.clone(), held);
            Value::Read { root: name, path }
        })
    }

    fn put(&self, writes: &mut Writes, roots: &mut BTreeMap<String, String>, slot: String, node: Node) -> Option<()> {
        let value = self.value(node, roots);
        writes.insert(slot, value).is_none().then_some(())
    }

    fn argument<'t>(&self, call: Node<'t>) -> Option<Node<'t>> {
        let arguments = children(self.field(call, "arguments")?);
        (arguments.len() == 1).then(|| arguments[0])
    }

    fn chain(&self, node: Node, writes: &mut Writes, roots: &mut BTreeMap<String, String>) -> Option<String> {
        let object = self.field(node, "object")?;
        if object.kind() != "method_invocation" {
            return None;
        }
        let name = self.text(self.field(object, "name")?);
        if matches!(name, "builder" | "newBuilder") {
            let bare = self.field(object, "arguments")?.named_child_count() == 0;
            return bare.then(|| self.named_class(self.field(object, "object")?)).flatten();
        }
        let owner = self.chain(object, writes, roots)?;
        self.put(writes, roots, name.to_string(), self.argument(object)?)?;
        Some(owner)
    }

    fn setters(&self, created: Node, writes: &mut Writes, roots: &mut BTreeMap<String, String>) -> Option<()> {
        let declarator = parent(created).filter(|held| held.kind() == "variable_declarator")?;
        let variable = self.text(self.field(declarator, "name")?);
        let declaration = parent(declarator)?;
        let block = parent(declaration).filter(|held| held.kind() == "block")?;
        let statements = children(block);
        let from = statements.iter().position(|held| held.id() == declaration.id())?;
        for statement in &statements[from + 1..] {
            let call = children(*statement)
                .first()
                .copied()
                .filter(|held| held.kind() == "method_invocation");
            let on_it = call.filter(|held| {
                self.field(*held, "object")
                    .is_some_and(|object| self.text(object) == variable)
            });
            let Some(call) = on_it.filter(|_| statement.kind() == "expression_statement") else {
                break;
            };
            let name = self.text(self.field(call, "name")?);
            if !name.starts_with("set") {
                break;
            }
            self.put(writes, roots, name.to_string(), self.argument(call)?)?;
        }
        Some(())
    }

    pub fn construction(&self, node: Node) -> Option<Construction> {
        let (mut writes, mut roots) = (Writes::new(), BTreeMap::new());
        let (shape, target) = match node.kind() {
            "object_creation_expression" => {
                let anonymous = children(node).iter().any(|child| child.kind() == "class_body");
                (!anonymous).then_some(())?;
                let arguments = children(self.field(node, "arguments")?);
                if arguments.is_empty() {
                    self.setters(node, &mut writes, &mut roots)?;
                    ("setters", self.class(node)?)
                } else {
                    for (at, argument) in arguments.iter().enumerate() {
                        self.put(
                            &mut writes,
                            &mut roots,
                            format!("{at:03}/{}", arguments.len()),
                            *argument,
                        )?;
                    }
                    ("constructor", self.class(node)?)
                }
            }
            "method_invocation" if self.text(self.field(node, "name")?) == "build" => {
                let owner = self.chain(node, &mut writes, &mut roots)?;
                let built = self.class(node);
                built.is_none_or(|built| built == owner).then_some(())?;
                ("builder", owner)
            }
            _ => return None,
        };
        let start = node.start_position();
        let line_start = node.start_byte() - start.column;
        let column = self.unit.file.text[line_start..node.start_byte()].chars().count() + 1;
        Some(Construction {
            file: self.unit.relative.clone(),
            start: node.start_byte(),
            line: start.row + 1,
            column,
            target,
            shape,
            writes,
            roots,
        })
    }
}
