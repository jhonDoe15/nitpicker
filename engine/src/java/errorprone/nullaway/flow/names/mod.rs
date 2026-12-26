//! The access path that names an expression, and the fields and record components it goes through.
use super::super::{Flow, annotated, map_method, strip};
use crate::engine::source::{children, parent};
use crate::java::types::expr::{Binding, Call, Receiver};
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use tree_sitter::Node;

mod keys;

impl<'a, 't> Flow<'a, 't> {
    /// A record component read as a field from a method of the record: whether it may be null.
    pub fn component(&self, usage: Node) -> Option<bool> {
        let name = self.text(usage);
        if self.locals.contains(name) {
            return None;
        }
        let mut current = parent(usage);
        while let Some(at) = current {
            match at.kind() {
                "compact_constructor_declaration"
                | "class_declaration"
                | "interface_declaration"
                | "enum_declaration" => return None,
                "record_declaration" => {
                    let parameters = at.child_by_field_name("parameters")?;
                    let found = children(parameters).into_iter().find(|part| {
                        part.child_by_field_name("name")
                            .is_some_and(|written| self.text(written) == name)
                    })?;
                    return Some(crate::java::helpers::marked_nullable(self.context.file, found));
                }
                _ => current = parent(at),
            }
        }
        None
    }

    pub fn field(&self, access: Node) -> Option<(&'a ClassInfo, &'a Field, bool)> {
        let resolver = self.context.resolver;
        let name = self.text(access.child_by_field_name("field")?);
        match resolver.receiver(access.child_by_field_name("object")?)? {
            Receiver::Static(owner) => resolver
                .index
                .field(&owner, name)
                .map(|(class, field)| (class, field, true)),
            Receiver::Value(Type::Class(owner, _)) => resolver
                .index
                .field(&owner, name)
                .map(|(class, field)| (class, field, false)),
            Receiver::Value(_) => None,
        }
    }

    /// Whether a field access reads a static field or goes through a type name: nothing is dereferenced then.
    pub fn fixed(&self, access: Node, found: Option<(&ClassInfo, &Field, bool)>) -> bool {
        match found {
            Some((_, field, fixed)) => fixed || field.flags & flag::STATIC != 0,
            None => access
                .child_by_field_name("object")
                .is_none_or(|object| !matches!(self.context.resolver.receiver(object), Some(Receiver::Value(_)))),
        }
    }

    pub fn nullable_field(&self, class: &ClassInfo, field: &Field) -> bool {
        field.flags & flag::NULLABLE != 0 && annotated(self.context, &class.name)
    }

    /// A value that a path can pass through: `this` and the like, besides real paths.
    pub fn base(&mut self, node: Node) -> Option<String> {
        let node = strip(node);
        match node.kind() {
            "this" | "super" => Some("this".to_string()),
            // A map read with a variable key ends a path: nothing is known about what is read from its result.
            "method_invocation" if self.variable_map_read(node) => None,
            _ => self.name_of(node),
        }
    }

    pub fn name_of(&mut self, node: Node) -> Option<String> {
        let node = strip(node);
        match node.kind() {
            "identifier" => self.name_of_identifier(node),
            "field_access" => {
                let (class, field, fixed) = self.field(node)?;
                if fixed || field.flags & flag::STATIC != 0 {
                    return Some(format!("{}.{}", class.name, field.name));
                }
                let base = self.base(node.child_by_field_name("object")?)?;
                Some(format!("{base}.{}", field.name))
            }
            "method_invocation" => self.call_name(node),
            "array_access" => self.element_name(node),
            _ => None,
        }
    }

    fn name_of_identifier(&self, node: Node) -> Option<String> {
        let resolver = self.context.resolver;
        let name = self.text(node);
        let Some(binding) = resolver.binding(node, name) else {
            return resolver.pattern_variable(node, name).map(|_| name.to_string());
        };
        Some(match binding {
            Binding::Local(_) if self.component(node).is_none() => name.to_string(),
            Binding::Field(_, class, field) if field.flags & flag::STATIC != 0 => {
                format!("{}.{}", class.name, field.name)
            }
            Binding::Local(_) | Binding::Field(..) => format!("this.{name}"),
        })
    }

    fn call_name(&mut self, node: Node) -> Option<String> {
        let resolver = self.context.resolver;
        let call = resolver.resolve_call(node)?;
        let arguments = Flow::arguments(node);
        if map_method(resolver, &call, "get", 1) {
            let key = self.key(arguments[0])?;
            let base = self.called_on(node)?;
            return Some(format!("{base}.get[{key}]"));
        }
        if map_method(resolver, &call, "remove", 1) {
            return None;
        }
        let constants: Option<Vec<String>> = arguments.iter().map(|argument| self.constant(*argument)).collect();
        let constants = constants?.join(",");
        let base = self.call_base(node, &call)?;
        Some(format!("{base}.{}({constants})", call.method.name))
    }

    fn call_base(&mut self, node: Node, call: &Call) -> Option<String> {
        if call.method.is_static {
            return Some(call.declaring.to_string());
        }
        self.called_on(node)
    }

    /// The path of the object a call is made on.
    fn called_on(&mut self, call: Node) -> Option<String> {
        match call.child_by_field_name("object") {
            Some(object) => self.base(object),
            None => Some("this".to_string()),
        }
    }

    fn element_name(&mut self, node: Node) -> Option<String> {
        let array = strip(node.child_by_field_name("array")?);
        let index = node.child_by_field_name("index")?;
        let is_followed = matches!(array.kind(), "identifier" | "field_access")
            && matches!(index.kind(), "decimal_integer_literal" | "identifier" | "field_access");
        if !is_followed {
            return None;
        }
        let base = self.name_of(array)?;
        Some(format!("{base}[{}]", self.text(index)))
    }
}
