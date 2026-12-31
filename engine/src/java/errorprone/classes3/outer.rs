//! Whether a class uses the instance of the class around it.
use super::super::Context;
use crate::engine::nodes::sitter::ancestors;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::helpers::is_anonymous_body;
use crate::java::types::expr::Binding;
use crate::java::types::model::{ClassInfo, Type, flag};
use crate::java::types::scope::type_parameter;
use tree_sitter::Node;

pub fn inner_member<'a>(context: &'a Context, name: &str) -> Option<&'a ClassInfo> {
    let index = context.resolver.index;
    let info = index.get(name)?;
    let (outer, _) = name.rsplit_once('.')?;
    let outer_info = index.get(outer)?;
    let is_static = info.flags & flag::STATIC != 0
        || info.is_interface
        || info.enum_constants.is_some()
        || info.flags & (flag::RECORD | flag::ANNOTATION) != 0
        || outer_info.is_interface;
    (!is_static).then_some(info)
}

/// The class and the classes around it, from the inside out.
fn with_outer_classes(context: &Context, own: &str) -> impl Iterator<Item = String> {
    let index = context.resolver.index;
    std::iter::successors(Some(own.to_string()), move |class| {
        let (up, _) = class.rsplit_once('.')?;
        index.has(up).then(|| up.to_string())
    })
}

fn generic_inner(context: &Context, name: &str, own: &str) -> bool {
    let index = context.resolver.index;
    let mut current = name;
    while inner_member(context, current).is_some() {
        let Some((outer, _)) = current.rsplit_once('.') else {
            return false;
        };
        let is_generic = index.get(outer).is_some_and(|info| !info.type_parameters.is_empty());
        let around = with_outer_classes(context, own).find(|class| is_generic && index.is_subtype(class, outer));
        if let Some(class) = around {
            return class == outer || extends_with_variables(context, class, outer);
        }
        current = outer;
    }
    false
}

/// Whether the class gives its own type variables to the generic class it extends.
fn extends_with_variables(context: &Context, class: String, outer: &str) -> bool {
    let index = context.resolver.index;
    let variables = index.get(&class).map_or_default(|info| {
        let names = info.type_parameters.iter().map(|(variable, _)| variable);
        names.map(|variable| Type::Variable(variable.clone())).collect()
    });
    let arguments = index.arguments_as(&Type::Class(class, variables), outer);
    arguments.is_some_and(|arguments| arguments.iter().any(Type::mentions_variable))
}

fn member_of_enclosing(context: &Context, own: &str, inner: &str) -> bool {
    let info = inner_member(context, inner);
    let Some((outer, _)) = info.and_then(|info| info.name.rsplit_once('.')) else {
        return false;
    };
    with_outer_classes(context, own).any(|class| context.resolver.index.is_subtype(&class, outer))
}

/// The class a `this` belongs to: the nearest class declaration, or the body of an anonymous class or enum constant.
fn holder(node: Node) -> Option<Node> {
    ancestors(node).find(|up| {
        is_anonymous_body(*up)
            || matches!(
                up.kind(),
                "class_declaration" | "enum_declaration" | "record_declaration" | "interface_declaration"
            )
    })
}

pub fn references_outer(context: &Context, class: Node, own: &str) -> bool {
    let inner = Inner { context, class, own };
    let mut found = false;
    let mut skip_until = 0usize;
    walk(class, |node| {
        if found || node.start_byte() < skip_until {
            return;
        }
        if matches!(node.kind(), "annotation" | "marker_annotation") {
            skip_until = node.end_byte();
        } else {
            found = inner.uses_outer(node);
        }
    });
    found
}

/// Whether the identifier stands for a value, not for a declaration or a part of another name.
fn is_value(node: Node) -> bool {
    let Some(above) = parent(node) else { return false };
    let is_field = |field: &str| {
        above
            .child_by_field_name(field)
            .is_some_and(|part| part.id() == node.id())
    };
    match above.kind() {
        "method_invocation" | "field_access" => is_field("object"),
        "variable_declarator" | "resource" | "enhanced_for_statement" => is_field("value"),
        "lambda_expression" => !is_field("parameters"),
        kind => !matches!(
            kind,
            "formal_parameter"
                | "method_declaration"
                | "scoped_identifier"
                | "labeled_statement"
                | "break_statement"
                | "continue_statement"
                | "scoped_type_identifier"
                | "enum_constant"
                | "class_declaration"
                | "interface_declaration"
                | "import_declaration"
                | "module_import_declaration"
                | "package_declaration"
                | "inferred_parameters"
                | "catch_formal_parameter"
                | "switch_label"
                | "annotation_type_element_declaration"
                | "record_declaration"
                | "enum_declaration"
        ),
    }
}

/// A class whose body is searched for uses of the instance around it.
struct Inner<'a, 'c, 't> {
    context: &'a Context<'c>,
    class: Node<'t>,
    own: &'a str,
}

impl Inner<'_, '_, '_> {
    fn uses_outer(&self, node: Node) -> bool {
        let (context, own) = (self.context, self.own);
        match node.kind() {
            "identifier" => is_value(node) && self.is_outer_field(node),
            "method_invocation" => self.calls_outer(node),
            "field_access" => node
                .child_by_field_name("field")
                .is_some_and(|field| matches!(context.text(field), "this" | "super")),
            "this" => {
                let is_elsewhere = parent(node).is_some_and(|above| {
                    matches!(
                        above.kind(),
                        "explicit_constructor_invocation" | "receiver_parameter" | "formal_parameter"
                    )
                });
                !is_elsewhere && holder(node).is_some_and(|holder| holder.id() != self.class.id())
            }
            "object_creation_expression" => self.creates_outer_member(node),
            "method_reference" => {
                let parts = children(node);
                parts.last().is_some_and(|last| context.text(*last) == "new")
                    && matches!(
                        parts.first().and_then(|first| context.resolver.type_node(*first)),
                        Some(Type::Class(name, _)) if member_of_enclosing(context, own, &name)
                    )
            }
            "type_identifier" => self.names_outer_type(node),
            _ => false,
        }
    }

    fn is_owned(&self, declaring: &str) -> bool {
        declaring == self.own || self.context.resolver.index.is_subtype(self.own, declaring)
    }

    fn is_outer_field(&self, node: Node) -> bool {
        let binding = self.context.resolver.binding(node, self.context.text(node));
        matches!(binding, Some(Binding::Field(_, info, field))
            if field.flags & flag::STATIC == 0 && !info.is_interface && !self.is_owned(&info.name))
    }

    fn calls_outer(&self, node: Node) -> bool {
        if let Some(object) = node.child_by_field_name("object") {
            return self.context.text(object).ends_with(".super");
        }
        let call = self.context.resolver.resolve_call(node);
        call.is_some_and(|call| !call.method.is_static && !self.is_owned(&call.declaring))
    }

    fn creates_outer_member(&self, node: Node) -> bool {
        let is_anonymous = children(node).iter().any(|part| part.kind() == "class_body");
        let is_qualified = named_children(node).first().is_some_and(|first| {
            node.child_by_field_name("type")
                .is_some_and(|kind| kind.start_byte() > first.start_byte())
                && first.kind() != "type_arguments"
                && !first.kind().ends_with("annotation")
        });
        is_anonymous && is_qualified
            || node.child_by_field_name("object").is_none()
                && super::super::parts::class_of(self.context, node)
                    .is_some_and(|name| member_of_enclosing(self.context, self.own, &name))
    }

    fn names_outer_type(&self, node: Node) -> bool {
        let (context, name) = (self.context, self.context.text(node));
        let above = parent(node).map_or_default(|above| above.kind());
        if above == "type_parameter" {
            return false;
        }
        if let Some(declared) = type_parameter(context.file, node, name) {
            let owner = parent(declared).and_then(parent);
            return owner.is_none_or(|owner| owner.id() != self.class.id());
        }
        above != "generic_type"
            && context
                .resolver
                .class_name(node, name)
                .is_some_and(|full| generic_inner(context, &full, self.own))
    }
}
