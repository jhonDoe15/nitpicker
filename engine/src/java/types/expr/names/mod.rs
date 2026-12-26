//! What a simple name stands for where it is used.
use super::{Binding, unwrap};
use crate::engine::source::{children, parent};
use crate::java::fields::Fields;
use crate::java::helpers::declarators;
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, class_at};
use tree_sitter::Node;

mod caught;
mod locals;
mod parameters;
mod patterns;

/// A name being looked up from its use outwards.
struct Lookup<'t, 'n> {
    usage: Node<'t>,
    name: &'n str,
    /// The part of the scope looked at that the name is used in.
    inner: Node<'t>,
}

fn origin(scope: &str) -> &'static str {
    match scope {
        "catch_clause" => "catch",
        "try_with_resources_statement" => "resource",
        _ => "local",
    }
}

impl<'a> Resolver<'a> {
    /// The binding of a name with where it is declared: `catch`, `resource`, `field`, `pattern` for a pattern variable
    /// that hides a field, or `local` for other local variables and parameters.
    pub fn binding_from(&self, usage: Node, name: &str) -> Option<(Binding<'a>, &'static str)> {
        let mut lookup = Lookup {
            usage,
            name,
            inner: usage,
        };
        let mut scope = parent(usage);
        while let Some(node) = scope {
            if let Some(found) = self.declared_in(node, &lookup) {
                return Some((found, origin(node.kind())));
            }
            let owner = class_at(self.scope, node, lookup.inner);
            if let Some(found) = owner.and_then(|owner| self.field_from(&lookup, node, &owner)) {
                return Some(found);
            }
            lookup.inner = node;
            scope = parent(node);
        }
        self.imported_field(&lookup)
    }

    /// The local variable or parameter with the name that `node` itself declares.
    fn declared_in(&self, node: Node, lookup: &Lookup) -> Option<Binding<'a>> {
        match node.kind() {
            "block" | "constructor_body" | "switch_block_statement_group" | "program" => self.block_local(node, lookup),
            "for_statement" => {
                let parts = children(node).into_iter();
                parts
                    .filter(|part| part.kind() == "local_variable_declaration")
                    .flat_map(|part| declarators(part).into_iter().map(move |declarator| (part, declarator)))
                    .find(|(_, declarator)| self.is_named(*declarator, lookup.name))
                    .map(|(part, declarator)| Binding::Local(self.local_type(part, Some(declarator))))
            }
            "enhanced_for_statement" => (self.is_named(node, lookup.name) && node.field("value") != Some(lookup.inner))
                .then(|| Binding::Local(self.loop_variable(node))),
            "try_with_resources_statement" => children(node.field("resources")?)
                .into_iter()
                .filter(|part| part.kind() == "resource" && part.start_byte() < lookup.usage.start_byte())
                .find(|resource| self.is_named(*resource, lookup.name))
                .map(|resource| Binding::Local(self.local_type(resource, None))),
            "catch_clause" => self.caught(node, lookup),
            "method_declaration"
            | "constructor_declaration"
            | "compact_constructor_declaration"
            | "lambda_expression"
            | "record_declaration" => self.parameter(node, lookup.name),
            _ => None,
        }
    }

    /// The type of a declared local variable, from its value when it is written `var`.
    fn local_type(&self, declaration: Node, declarator: Option<Node>) -> Option<Type> {
        let written = declaration.field("type")?;
        if self.inferred_local(self.file.text_of(written)) {
            return self.type_of(declarator.unwrap_or(declaration).field("value")?);
        }
        self.declared_type(declaration, declarator)
    }

    fn loop_variable(&self, node: Node) -> Option<Type> {
        let written = node.field("type").map(|kind| self.file.text_of(kind));
        if written.is_some_and(|written| !self.inferred_local(written)) {
            return self.declared_type(node, None);
        }
        self.loop_element(self.type_of(node.field("value")?)?)
    }

    /// The field with the name in the class `owner`, whose body is `class`, or the pattern variable that hides it.
    fn field_from(&self, lookup: &Lookup, class: Node, owner: &str) -> Option<(Binding<'a>, &'static str)> {
        let (declaring, field) = self.index.field(owner, lookup.name)?;
        Some(match self.pattern_over_field(lookup.usage, lookup.name, class) {
            Some(bound) => (Binding::Local(bound), "pattern"),
            None => (Binding::Field(self.own_type(owner), declaring, field), "field"),
        })
    }

    fn imported_field(&self, lookup: &Lookup) -> Option<(Binding<'a>, &'static str)> {
        let single = self.scope.static_single.get(lookup.name).into_iter().flatten();
        single.chain(&self.scope.static_on_demand).find_map(|owner| {
            let owner = if self.index.has(owner) {
                owner.clone()
            } else {
                self.class_name(lookup.usage, owner)?
            };
            let (declaring, field) = self.index.field(&owner, lookup.name)?;
            let file = self.file.tree.root_node();
            Some(match self.pattern_over_field(lookup.usage, lookup.name, file) {
                Some(bound) => (Binding::Local(bound), "pattern"),
                None => (Binding::Field(Type::class(&owner), declaring, field), "field"),
            })
        })
    }

    /// The name of the anonymous class an expression creates, or the `var` it reads was given.
    pub fn anonymous_type_of(&self, object: Node) -> Option<String> {
        let object = unwrap(object);
        if creates_anonymous(object) {
            return self.scope.names.get(&object.id()).cloned();
        }
        if object.kind() != "identifier" {
            return None;
        }
        let name = self.file.text_of(object);
        let (statement, declarator) = std::iter::successors(parent(object), |node| parent(*node))
            .filter(|node| {
                matches!(
                    node.kind(),
                    "block" | "constructor_body" | "switch_block_statement_group"
                )
            })
            .flat_map(children)
            .filter(|part| part.kind() == "local_variable_declaration" && part.end_byte() <= object.start_byte())
            .flat_map(|statement| declarators(statement).into_iter().map(move |part| (statement, part)))
            .find(|(_, part)| {
                part.field("name")
                    .is_some_and(|written| self.file.text_of(written) == name)
            })?;
        let is_var = self.file.text_of(statement.field("type")?) == "var";
        let value = declarator.field("value").map(unwrap)?;
        let named = is_var && creates_anonymous(value);
        self.scope.names.get(&value.id()).filter(|_| named).cloned()
    }
}

fn creates_anonymous(node: Node) -> bool {
    node.kind() == "object_creation_expression" && children(node).iter().any(|part| part.kind() == "class_body")
}
