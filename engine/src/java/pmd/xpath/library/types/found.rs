//! Finding the type of a node, by what the node is.
use super::super::super::eval::Machine;
use super::{TYPE_NODES, TYPED};
use crate::engine::source::parent;
use crate::java::pmd::tree::ROOT;
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;

fn array_of(element: Type, depth: usize) -> Type {
    (0..depth).fold(element, |kind, _| Type::Array(Box::new(kind)))
}

impl Machine<'_, '_> {
    pub fn find_type(&self, id: u32) -> Option<Type> {
        let node = &self.tree.nodes[id as usize];
        if TYPE_NODES.contains(&node.name) {
            return self.written_type(id);
        }
        if !TYPED.contains(&node.name) {
            return None;
        }
        match node.name {
            "ArrayAllocation" | "ConstructorCall" | "CastExpression" => self
                .resolver
                .type_of(node.source?)
                .or_else(|| self.unresolved_result(id)),
            "TypeExpression" | "Annotation" | "PatternExpression" => self.node_type(*node.children.first()?),
            "TypePattern" | "RecordPattern" => self.node_type(self.kid(id, TYPE_NODES)?),
            "TypeParameter" => {
                let bound = self.kid(id, TYPE_NODES).and_then(|bound| self.node_type(bound));
                Some(bound.unwrap_or(Type::class("java.lang.Object")))
            }
            "ExplicitConstructorInvocation" => self.resolver.call_formals(node.source?).map(|(call, _)| call.receiver),
            "SwitchExpression" => self.switch_type(id),
            "ClassDeclaration"
            | "EnumDeclaration"
            | "RecordDeclaration"
            | "AnnotationTypeDeclaration"
            | "AnonymousClassDeclaration" => {
                let source = node.source?;
                let names = &self.resolver.scope.names;
                let name = names.get(&source.id()).or_else(|| names.get(&parent(source)?.id()))?;
                Some(self.resolver.index.declared(name))
            }
            "EnumConstant" => self.node_type(self.enum_around(id)?),
            "FormalParameter" | "LambdaParameter" | "RecordComponent" => self.node_type(self.kid(id, &["VariableId"])?),
            "VariableId" => self.variable_type(id),
            "VariableAccess" | "FieldAccess" => match self.resolver.receiver(node.source?)? {
                Receiver::Value(kind) => Some(kind),
                Receiver::Static(_) => None,
            },
            "NullLiteral" => Some(Type::Null),
            _ => self.resolver.type_of(node.source?),
        }
    }

    /// The type a type node writes.
    fn written_type(&self, id: u32) -> Option<Type> {
        let node = &self.tree.nodes[id as usize];
        match node.name {
            "ArrayType" => {
                let element = self.node_type(*node.children.first()?)?;
                Some(array_of(element, self.dimensions(id).unwrap_or(1)))
            }
            "IntersectionType" => self.node_type(*node.children.first()?),
            "UnionType" => {
                let mut parts = node.children.iter().filter_map(|kid| self.node_type(*kid));
                let first = parts.next()?;
                Some(parts.fold(first, |joined, next| self.resolver.shared(&joined, &next)))
            }
            name => {
                let source = node.source?;
                let named = || match self.resolver.receiver(source)? {
                    Receiver::Static(name) => Some(Type::class(&name)),
                    Receiver::Value(_) => None,
                };
                let found = self.resolver.type_node(source).or_else(named);
                found.or_else(|| {
                    if name == "ClassType" {
                        self.unresolved_class(id)
                    } else {
                        None
                    }
                })
            }
        }
    }

    /// How many dimensions are written after a type or a variable name.
    fn dimensions(&self, id: u32) -> Option<usize> {
        let dimensions = self.kid(id, &["ArrayDimensions"])?;
        Some(self.tree.nodes[dimensions as usize].children.len())
    }

    /// The type of a creation or a cast whose class is unknown.
    fn unresolved_result(&self, id: u32) -> Option<Type> {
        if self.kid(id, &["AnonymousClassDeclaration"]).is_some() {
            return None;
        }
        let written = self.node_type(self.kid(id, &["ArrayType", "ClassType"])?);
        written.filter(|kind| self.unresolved(kind))
    }

    fn enum_around(&self, id: u32) -> Option<u32> {
        let nodes = &self.tree.nodes;
        let mut holder = nodes[id as usize].parent;
        while holder != ROOT && nodes[holder as usize].name != "EnumDeclaration" {
            holder = nodes[holder as usize].parent;
        }
        (holder != ROOT).then_some(holder)
    }

    fn variable_type(&self, id: u32) -> Option<Type> {
        let node = &self.tree.nodes[id as usize];
        if let Some(written) = self.declared_type(id) {
            return Some(array_of(self.node_type(written)?, self.dimensions(id).unwrap_or(0)));
        }
        match node.source.and_then(|source| self.resolver.receiver(source)) {
            Some(Receiver::Value(kind)) => Some(kind),
            Some(Receiver::Static(_)) => None,
            // `var name = value`: the type of the value.
            None => {
                let declarator = &self.tree.nodes[node.parent as usize];
                let value = declarator.children.get(1);
                self.node_type(*value.filter(|_| declarator.name == "VariableDeclarator")?)
            }
        }
    }

    /// The class PMD makes up for a class type it cannot resolve: the written name, without type arguments.
    fn unresolved_class(&self, id: u32) -> Option<Type> {
        let source = self.tree.nodes[id as usize].source?;
        let words = self.resolver.file.text_of(source).split_whitespace();
        let mut name = String::new();
        let mut depth = 0;
        for character in words.filter(|word| !word.starts_with('@')).flat_map(str::chars) {
            match character {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ if depth == 0 => name.push(character),
                _ => {}
            }
        }
        let is_plain =
            |part: &str| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
        name.split('.').all(is_plain).then(|| Type::class(&name))
    }
}
