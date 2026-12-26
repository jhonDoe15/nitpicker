//! The type of a switch expression.
use super::super::super::eval::Machine;
use crate::java::types::model::Type;

fn wider(left: Type, right: Type) -> Type {
    let rank = |kind: &Type| {
        const NUMBERS: [&str; 7] = ["byte", "short", "char", "int", "long", "float", "double"];
        match kind {
            Type::Primitive(name) => NUMBERS.iter().position(|known| known == name),
            _ => None,
        }
    };
    if rank(&left) >= rank(&right) { left } else { right }
}

impl Machine<'_, '_> {
    /// A switch expression has the type its branches agree on: the same type, or the wider number.
    pub fn switch_type(&self, id: u32) -> Option<Type> {
        let mut kinds = self
            .switch_results(id)
            .into_iter()
            .filter_map(|value| self.node_type(value))
            .filter(|kind| !matches!(kind, Type::Null));
        let first = kinds.next()?;
        Some(kinds.fold(first, |joined, next| match (&joined, &next) {
            (a, b) if a == b => joined,
            (Type::Primitive(_), Type::Primitive(_)) => wider(joined, next),
            (Type::Class(..), Type::Class(..)) => self.resolver.shared(&joined, &next),
            _ => joined,
        }))
    }

    /// The expressions whose value the switch can have.
    fn switch_results(&self, id: u32) -> Vec<u32> {
        let nodes = &self.tree.nodes;
        let mut results = Vec::new();
        let mut stack: Vec<u32> = nodes[id as usize].children.iter().skip(1).copied().collect();
        while let Some(at) = stack.pop() {
            let node = &nodes[at as usize];
            match node.name {
                "SwitchArrowBranch" => {
                    let last = node.children.last().copied();
                    match last.map(|last| (last, nodes[last as usize].name)) {
                        Some((_, "ThrowStatement")) | None => {}
                        Some((block, "Block")) => stack.push(block),
                        Some((value, _)) => results.push(value),
                    }
                }
                "YieldStatement" => results.extend(node.children.first()),
                "SwitchExpression" | "LambdaExpression" | "ClassBody" | "SwitchLabel" => {}
                _ => stack.extend(node.children.iter().copied()),
            }
        }
        results
    }
}
