use crate::engine::source::{SourceFile, parent};
use crate::java::types::expr::unwrap;
use crate::java::types::index::simple_name;
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use crate::repeated::{Atom, Home, decided};
use std::collections::HashSet;
use tree_sitter::Node;

mod home;
mod receiver;

pub struct Condition<'t> {
    pub node: Node<'t>,
    pub subject: String,
    pub atoms: Vec<Atom>,
    pub negated: bool,
    pub home: Option<Home>,
}

pub struct Reader<'a> {
    pub project: &'a JavaProject,
    pub file: &'a SourceFile,
    pub scope: &'a FileScope,
    pub resolver: Resolver<'a>,
    pub constants: &'a HashSet<String>,
}

struct Operand<'t> {
    receiver: Option<Node<'t>>,
    atom: Atom,
}

fn operator<'s>(file: &'s SourceFile, node: Node) -> Option<&'s str> {
    node.child_by_field_name("operator").map(|held| file.text_of(held))
}

impl<'a> Reader<'a> {
    fn chain<'t>(&self, node: Node<'t>, joined: &str, out: &mut Vec<Node<'t>>) {
        let node = unwrap(node);
        let same = node.kind() == "binary_expression" && operator(self.file, node) == Some(joined);
        match (
            same,
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        ) {
            (true, Some(left), Some(right)) => {
                self.chain(left, joined, out);
                self.chain(right, joined, out);
            }
            _ => out.push(node),
        }
    }

    fn boolean(&self, node: Node) -> bool {
        matches!(self.resolver.type_of(node), Some(Type::Primitive("boolean")))
            || matches!(self.resolver.type_of(node), Some(Type::Class(name, _)) if name == "java.lang.Boolean")
    }

    fn read<'t>(&self, node: Node<'t>) -> Option<(Option<Node<'t>>, String)> {
        match node.kind() {
            "method_invocation" => {
                let arguments = node.child_by_field_name("arguments")?;
                let name = node.child_by_field_name("name")?;
                (arguments.named_child_count() == 0).then(|| {
                    (
                        node.child_by_field_name("object"),
                        format!("{}()", self.file.text_of(name)),
                    )
                })
            }
            "field_access" => {
                let field = node.child_by_field_name("field")?;
                Some((node.child_by_field_name("object"), self.file.text_of(field).to_string()))
            }
            _ => None,
        }
    }

    fn constant(&self, node: Node) -> Option<String> {
        let node = unwrap(node);
        let (name, qualifier) = match node.kind() {
            "field_access" => (node.child_by_field_name("field")?, node.child_by_field_name("object")),
            "identifier" => (node, None),
            _ => return None,
        };
        let name = self.file.text_of(name);
        let Type::Class(owner, _) = self.resolver.type_of(node)? else {
            return None;
        };
        let listed = self.constants.contains(&format!("{owner}.{name}"));
        let named = match qualifier {
            Some(held) => simple_name(self.file.text_of(held)) == simple_name(&owner),
            None => self.imported(name, &owner),
        };
        (listed && named).then(|| format!("{owner}.{name}"))
    }

    fn imported(&self, name: &str, owner: &str) -> bool {
        let written = owner.replace('$', ".");
        let single = self
            .scope
            .static_single
            .get(name)
            .is_some_and(|held| held.contains(&written));
        single || self.scope.static_on_demand.contains(&written)
    }

    fn operand<'t>(&self, node: Node<'t>) -> Option<Operand<'t>> {
        let mut node = unwrap(node);
        let mut negated = false;
        while node.kind() == "unary_expression" && operator(self.file, node) == Some("!") {
            node = unwrap(node.child_by_field_name("operand")?);
            negated = !negated;
        }
        if node.kind() == "binary_expression" {
            let unequal = match operator(self.file, node)? {
                "==" => false,
                "!=" => true,
                _ => return None,
            };
            let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
            let (read, constant) = match self.constant(right) {
                Some(constant) => (unwrap(left), constant),
                None => (unwrap(right), self.constant(left)?),
            };
            let (receiver, member) = self.read(read)?;
            let atom = Atom {
                negated: negated != unequal,
                member,
                constant: Some(constant),
            };
            return Some(Operand { receiver, atom });
        }
        let (receiver, member) = self.read(node)?;
        (node.kind() == "method_invocation" && self.boolean(node)).then_some(Operand {
            receiver,
            atom: Atom {
                negated,
                member,
                constant: None,
            },
        })
    }

    fn subject(&self, receiver: Option<Node>, at: Node) -> Option<String> {
        let name = match receiver {
            Some(object) => match self.resolver.type_of(object)? {
                Type::Class(name, _) => name,
                _ => return None,
            },
            None => enclosing_types(self.scope, at).into_iter().next()?,
        };
        let named = receiver.is_some_and(|object| {
            object.kind() == "identifier" && name.rsplit(['.', '$']).next() == Some(self.file.text_of(object))
        });
        (!named && self.project.sources.contains_key(&name)).then_some(name)
    }

    pub fn condition<'t>(&self, node: Node<'t>) -> Option<Condition<'t>> {
        if node.kind() != "binary_expression" {
            return None;
        }
        let joined = operator(self.file, node).filter(|held| matches!(*held, "&&" | "||"))?;
        let mut outer = parent(node);
        while let Some(held) = outer.filter(|held| held.kind() == "parenthesized_expression") {
            outer = parent(held);
        }
        if outer.is_some_and(|held| held.kind() == "binary_expression" && operator(self.file, held) == Some(joined)) {
            return None;
        }
        let mut parts = Vec::new();
        self.chain(node, joined, &mut parts);
        let operands: Vec<Operand> = parts
            .into_iter()
            .map(|part| self.operand(part))
            .collect::<Option<_>>()?;
        let spelled = |operand: &Operand| {
            operand
                .receiver
                .map_or("this".to_string(), |held| self.file.text_of(held).to_string())
        };
        let receiver = spelled(operands.first()?);
        let fixed = operands.first()?.receiver.is_none_or(|held| self.fixed(held));
        if !fixed || operands.iter().any(|operand| spelled(operand) != receiver) {
            return None;
        }
        let subject = self.subject(operands.first()?.receiver, node)?;
        let negated = joined == "&&";
        let atoms = decided(operands.into_iter().map(|operand| operand.atom).collect(), negated)?;
        let home = (receiver == "this")
            .then(|| self.answering(node, &subject, negated))
            .flatten();
        Some(Condition {
            node,
            subject,
            atoms,
            negated,
            home,
        })
    }
}
