//! The type PMD gives a node of its tree, and the tests rules make on it.
mod captured;
mod found;
mod switched;

use super::super::eval::{Focus, Machine};
use super::super::value::Item;
use super::timed;
use crate::java::pmd::tree::ROOT;
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use std::borrow::Cow;
use std::rc::Rc;

const TYPE_NODES: &[&str] = &[
    "ClassType",
    "PrimitiveType",
    "ArrayType",
    "IntersectionType",
    "UnionType",
    "WildcardType",
    "VoidType",
];
/// The nodes PMD gives a type, next to the type nodes above.
const TYPED: &[&str] = &[
    "VariableAccess",
    "MethodCall",
    "VariableId",
    "FormalParameter",
    "TypeExpression",
    "StringLiteral",
    "InfixExpression",
    "FieldAccess",
    "NumericLiteral",
    "ConstructorCall",
    "AssignmentExpression",
    "ThisExpression",
    "LambdaExpression",
    "ClassDeclaration",
    "LambdaParameter",
    "Annotation",
    "MethodReference",
    "NullLiteral",
    "UnaryExpression",
    "BooleanLiteral",
    "ClassLiteral",
    "ArrayAccess",
    "CastExpression",
    "ConditionalExpression",
    "RecordComponent",
    "PatternExpression",
    "TypePattern",
    "RecordPattern",
    "CharLiteral",
    "RecordDeclaration",
    "EnumConstant",
    "ArrayAllocation",
    "AnonymousClassDeclaration",
    "ArrayInitializer",
    "EnumDeclaration",
    "SwitchExpression",
    "AnnotationTypeDeclaration",
    "SuperExpression",
    "ExplicitConstructorInvocation",
    "TypeParameter",
    "TemplateExpression",
];

/// A class name in the way the type index writes it: `Map.Entry` for the binary `Map$Entry`.
pub fn dotted(name: &str) -> Cow<'_, str> {
    if name.contains('$') {
        name.replace('$', ".").into()
    } else {
        name.into()
    }
}

fn element(kind: &Type) -> &Type {
    let mut kind = kind;
    while let Type::Array(element) = kind {
        kind = element;
    }
    kind
}

/// Whether the type has a canonical name: no local or anonymous class (`Outer.1Local`, `Outer.1`) inside. PMD's
/// TypeTestUtil answers false for every type without one.
pub fn canonical(kind: &Type) -> bool {
    match element(kind) {
        Type::Class(name, _) if !name.contains('&') => !name
            .split('.')
            .any(|part| part.starts_with(|c: char| c.is_ascii_digit())),
        _ => true,
    }
}

fn is_variable(kind: &Type) -> bool {
    matches!(element(kind), Type::Variable(_))
}

impl Machine<'_, '_> {
    /// Whether PMD types the node with a type variable or a captured wildcard, which the engine types with its bound:
    /// PMD then tests the bound, whatever its name.
    pub fn bound_typed(&self, id: u32) -> bool {
        self.names_variable(id) || self.captured_result(id).is_some()
    }

    /// A class type of a class neither the sources nor the class path hold.
    pub fn unresolved(&self, kind: &Type) -> bool {
        matches!(element(kind), Type::Class(name, _) if !name.contains('&') && self.resolver.index.get(name).is_none())
    }

    pub fn kind_is(&self, kind: &Type, name: &str) -> bool {
        match kind {
            Type::Class(actual, _) if self.unresolved(kind) => actual == name,
            Type::Class(actual, _) => self.resolver.index.is_subtype(actual, name),
            Type::Array(element) => match name.strip_suffix("[]") {
                Some(inner) => match element.as_ref() {
                    Type::Primitive(primitive) => *primitive == inner,
                    other => self.kind_is(other, inner),
                },
                None => matches!(
                    name,
                    "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable"
                ),
            },
            Type::Null => name.contains('.') || name.ends_with("[]"),
            // PMD gives a call of a void method the type void, and it is also an Object there.
            Type::Primitive("void") => name == "java.lang.Object" || name == "void",
            other => other.erased().name() == name,
        }
    }

    /// The type PMD gives a node of the tree.
    pub fn node_type(&self, id: u32) -> Option<Type> {
        self.kept_type(id).map(|kind| kind.as_ref().clone())
    }

    fn kept_type(&self, id: u32) -> Option<Rc<Type>> {
        if let Some(known) = self.types.borrow().get(&id) {
            return known.clone();
        }
        let found = timed(|| self.find_type(id)).map(Rc::new);
        self.types.borrow_mut().insert(id, found.clone());
        found
    }

    pub fn node_type_is(&self, id: u32, name: &str, exactly: bool) -> bool {
        self.type_is(&Focus::on(&Item::Node(id)), name, exactly)
    }

    pub(crate) fn type_is(&self, focus: &Focus, name: &str, exactly: bool) -> bool {
        let Some(Item::Node(id)) = focus.item else { return false };
        let Some(kind) = self.kept_type(*id) else { return false };
        let kind = kind.as_ref();
        let dotted = dotted(name);
        let name = dotted.as_ref();
        if exactly {
            // A type variable is exactly no class, not even the class it erases to.
            return !matches!(kind, Type::Null | Type::Variable(_) | Type::Wildcard)
                && kind.erased().name() == name
                && !self.names_variable(*id);
        }
        (canonical(kind) || self.bound_typed(*id)) && self.kind_is(kind, name)
    }

    /// The first child of a node with one of these names.
    pub fn kid(&self, id: u32, names: &[&str]) -> Option<u32> {
        let mut kids = self.tree.nodes[id as usize].children.iter().copied();
        kids.find(|kid| names.contains(&self.tree.nodes[*kid as usize].name))
    }

    /// The type written on the declaration of a variable.
    fn declared_type(&self, variable: u32) -> Option<u32> {
        let nodes = &self.tree.nodes;
        let mut holder = nodes[variable as usize].parent;
        if holder != ROOT && nodes[holder as usize].name == "VariableDeclarator" {
            holder = nodes[holder as usize].parent;
        }
        if holder == ROOT {
            None
        } else {
            self.kid(holder, TYPE_NODES)
        }
    }

    /// Whether the node has the type of a type variable, alone or as the element of an array. The engine types such a
    /// node with the bound of the variable, and PMD with the variable, which is exactly no class.
    fn names_variable(&self, id: u32) -> bool {
        let node = &self.tree.nodes[id as usize];
        let symbolic = || self.symbolic.get_or_init(|| self.resolver.symbolic());
        let named = |kid: Option<u32>| kid.is_some_and(|kid| self.names_variable(kid));
        match node.name {
            "ArrayType" | "CastExpression" => named(node.children.first().copied()),
            "ClassType" => {
                let written = node.source.and_then(|source| self.resolver.written(source, true));
                written.is_some_and(|kind| is_variable(&kind))
            }
            "FormalParameter" | "LambdaParameter" | "RecordComponent" => named(self.kid(id, &["VariableId"])),
            "VariableId" => named(self.declared_type(id)),
            "VariableAccess" | "FieldAccess" => {
                let receiver = node.source.and_then(|source| symbolic().receiver(source));
                matches!(receiver, Some(Receiver::Value(kind)) if is_variable(&kind))
            }
            name if TYPED.contains(&name) => {
                let kind = node.source.and_then(|source| symbolic().type_of(source));
                kind.is_some_and(|kind| is_variable(&kind))
            }
            _ => false,
        }
    }
}
