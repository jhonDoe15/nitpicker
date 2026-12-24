use crate::engine::source::{SourceFile, parent};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use tree_sitter::Node;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Atom {
    pub negated: bool,
    pub member: String,
    pub constant: Option<String>,
}

pub struct Condition<'t> {
    pub node: Node<'t>,
    pub subject: String,
    pub atoms: Vec<Atom>,
    pub method: Option<String>,
}

pub struct Reader<'a> {
    pub project: &'a JavaProject,
    pub file: &'a SourceFile,
    pub scope: &'a FileScope,
    pub resolver: Resolver<'a>,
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
        match (same, node.child_by_field_name("left"), node.child_by_field_name("right")) {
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
                (arguments.named_child_count() == 0)
                    .then(|| (node.child_by_field_name("object"), format!("{}()", self.file.text_of(name))))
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
        let name = match node.kind() {
            "field_access" => node.child_by_field_name("field")?,
            "identifier" => node,
            _ => return None,
        };
        let name = self.file.text_of(name);
        let upper = name.chars().any(char::is_uppercase) && !name.chars().any(char::is_lowercase);
        let Type::Class(owner, _) = self.resolver.type_of(node)? else { return None };
        let listed = self.project.index.get(&owner)?.enum_constants.is_some();
        (upper && listed).then(|| format!("{owner}.{name}"))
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
            let atom = Atom { negated: negated != unequal, member, constant: Some(constant) };
            return Some(Operand { receiver, atom });
        }
        let (receiver, member) = self.read(node)?;
        (node.kind() == "method_invocation" && self.boolean(node))
            .then_some(Operand { receiver, atom: Atom { negated, member, constant: None } })
    }

    fn answering(&self, condition: Node) -> Option<String> {
        let returned = parent(condition).filter(|held| held.kind() == "return_statement")?;
        let body = parent(returned).filter(|held| held.kind() == "block" && held.named_child_count() == 1)?;
        let method = parent(body).filter(|held| held.kind() == "method_declaration")?;
        let parameters = method.child_by_field_name("parameters")?;
        let name = method.child_by_field_name("name")?;
        (parameters.named_child_count() == 0).then(|| self.file.text_of(name).to_string())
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
        let operands: Vec<Operand> = parts.into_iter().map(|part| self.operand(part)).collect::<Option<_>>()?;
        let spelled =
            |operand: &Operand| operand.receiver.map_or("this".to_string(), |held| self.file.text_of(held).to_string());
        let receiver = spelled(operands.first()?);
        if operands.iter().any(|operand| spelled(operand) != receiver) {
            return None;
        }
        let subject = self.subject(operands.first()?.receiver, node)?;
        let any = joined == "||";
        let mut atoms: Vec<Atom> = operands.into_iter().map(|operand| operand.atom).collect();
        if !any {
            atoms.iter_mut().for_each(|atom| atom.negated = !atom.negated);
        }
        atoms.sort();
        atoms.dedup();
        let mut members: Vec<&str> = atoms.iter().map(|atom| atom.member.as_str()).collect();
        members.sort_unstable();
        members.dedup();
        let method = (receiver == "this").then(|| self.answering(node)).flatten();
        (members.len() >= 2).then_some(Condition { node, subject, atoms, method })
    }
}
