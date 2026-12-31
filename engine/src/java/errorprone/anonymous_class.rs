//! UnnecessaryAnonymousClass: a private final field set to an anonymous class that only implements a functional interface.
use super::Context;
use super::boxed::effectively_private;
use super::fix_helpers::remove_modifiers;
use super::fixes::Fix;
use super::hierarchy::{declared_method, super_methods};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::{declarators, has_modifier, modifiers};
use crate::java::types::expr::Binding;
use tree_sitter::Node;

const MESSAGE: &str = "Implementing a functional interface is unnecessary; prefer to implement the functional interface method directly and use a method reference instead.";

/// The start and end of a replaced range, and its new text.
type Edit = (usize, usize, String);

fn lower_camel(name: &str) -> String {
    let mut out = String::new();
    for (index, word) in name.split('_').enumerate() {
        if index == 0 {
            out.push_str(&word.to_lowercase());
        } else {
            let mut letters = word.chars();
            if let Some(first) = letters.next() {
                out.extend(first.to_uppercase());
                out.push_str(&letters.as_str().to_lowercase());
            }
        }
    }
    out
}

fn is_use(context: &Context, node: Node, owner: &str, name: &str) -> bool {
    match node.kind() {
        "identifier" => {
            let Some(up) = parent(node) else { return false };
            let skipped = match up.kind() {
                "method_invocation" => up.child_by_field_name("name") == Some(node),
                "field_access" => up.child_by_field_name("field") == Some(node),
                "variable_declarator" | "formal_parameter" | "method_declaration" | "class_declaration" => {
                    up.child_by_field_name("name") == Some(node)
                }
                _ => false,
            };
            !skipped
                && context.text(node) == name
                && matches!(
                    context.resolver.binding(node, name),
                    Some(Binding::Field(_, declaring, field)) if declaring.name == owner && field.name == name
                )
        }
        "field_access" => {
            node.child_by_field_name("field")
                .is_some_and(|field| context.text(field) == name)
                && super::lookup::field_of(context, node)
                    .is_some_and(|(declaring, field)| declaring.name == owner && field.name == name)
        }
        _ => false,
    }
}

/// The replacement for one use, or `None` when something other than the method is used on the field.
fn use_edit(context: &Context, node: Node, new_name: &str, is_static: bool, owner: &str) -> Option<Edit> {
    let up = parent(node)?;
    if up.kind() == "method_invocation" && up.child_by_field_name("object") == Some(node)
        || up.kind() == "field_access" && up.child_by_field_name("object") == Some(node)
    {
        let abstract_method = up.kind() == "method_invocation"
            && context
                .resolver
                .resolve_call(up)
                .is_some_and(|resolved| resolved.method.is_abstract);
        if !abstract_method {
            return None;
        }
        let start = match node.kind() {
            "identifier" => node.start_byte(),
            _ => node
                .child_by_field_name("object")
                .map_or(node.start_byte(), |object| object.end_byte()),
        };
        let end = up
            .child_by_field_name("name")
            .map_or(up.end_byte(), |name| name.end_byte());
        return Some((start, end, new_name.to_string()));
    }
    let class = if is_static {
        owner.rsplit('.').next().unwrap_or(owner).to_string()
    } else {
        "this".to_string()
    };
    Some((node.start_byte(), node.end_byte(), format!("{class}::{new_name}")))
}

pub fn unnecessary_anonymous_class(context: &Context, declaration: Node) {
    if declaration.tag() != "field_declaration" {
        return;
    }
    let Some(found) = Implementation::of(declaration) else {
        return;
    };
    if found.is_functional(context) && !is_spied(context, declaration) {
        found.report(context);
    }
}

/// A private final field and the one method of the anonymous class it is set to.
struct Implementation<'t> {
    declaration: Node<'t>,
    declarator: Node<'t>,
    name: Node<'t>,
    method: Node<'t>,
    method_name: Node<'t>,
}

/// The only member of the anonymous class a value creates.
fn only_member(value: Node) -> Option<Node> {
    if value.kind() != "object_creation_expression" {
        return None;
    }
    let body = children(value).into_iter().find(|part| part.kind() == "class_body")?;
    let mut members = named_children(body)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"));
    let only = members.next()?;
    members.next().is_none().then_some(only)
}

/// Mockito wraps the object of such a field, which a method reference is not.
fn is_spied(context: &Context, declaration: Node) -> bool {
    super::hierarchy::annotation_names(context, declaration)
        .iter()
        .any(|written| context.resolver.class_name(declaration, written).as_deref() == Some("org.mockito.Spy"))
}

/// Takes the edits that touch the method's body out of `edits` and returns the body's text with them made.
fn edited_body(context: &Context, body: Node, edits: &mut Vec<Edit>) -> String {
    let (from, to) = (body.start_byte(), body.end_byte());
    let mut text = context.text(body).to_string();
    for (start, end, replacement) in edits.extract_if(.., |(start, end, _)| *start <= to && from <= *end) {
        text.replace_range(start.saturating_sub(from)..end.saturating_sub(from), &replacement);
    }
    text
}

impl<'t> Implementation<'t> {
    fn of(declaration: Node<'t>) -> Option<Self> {
        let list = declarators(declaration);
        let [declarator] = list.as_slice() else { return None };
        let name = declarator.child_by_field_name("name")?;
        let method = only_member(declarator.child_by_field_name("value")?)?;
        let is_constant = effectively_private(declaration) && has_modifier(declaration, "final");
        if method.kind() != "method_declaration" || !is_constant {
            return None;
        }
        Some(Self {
            declaration,
            declarator: *declarator,
            name,
            method,
            method_name: method.child_by_field_name("name")?,
        })
    }

    /// Whether the method implements the one abstract method of the field's type.
    fn is_functional(&self, context: &Context) -> bool {
        let index = context.resolver.index;
        let kind = self
            .declaration
            .child_by_field_name("type")
            .and_then(|written| context.resolver.type_node(written));
        let Some((owner, functional)) = kind.and_then(|kind| index.functional_method(&kind.erased().name())) else {
            return false;
        };
        context.text(self.method_name) == functional.name
            && declared_method(context, self.method).is_some_and(|(origin, declared)| {
                super_methods(index, origin, declared)
                    .iter()
                    .any(|(above, method)| above.name == owner.name && method.name == functional.name)
            })
    }

    fn report(&self, context: &Context) {
        let variable = context.text(self.name);
        let is_static = has_modifier(self.declaration, "static");
        let new_name = if is_static {
            lower_camel(variable)
        } else {
            variable.to_string()
        };
        let Some(mut edits) = self.use_edits(context, &new_name, is_static) else {
            return;
        };
        let Some(body) = self.method.child_by_field_name("body") else {
            return;
        };
        let text = edited_body(context, body, &mut edits);
        let mut fix = self.unwrapped(new_name);
        for (start, end, replacement) in edits {
            fix = fix.and(start, end, replacement);
        }
        fix = fix.and(body.start_byte(), body.end_byte(), text);
        let at = self.name.start_byte();
        context.report_fixed("UnnecessaryAnonymousClass", self.declarator, at, MESSAGE, &[fix]);
    }

    /// The edits of every use of the field, the last one first, or `None` when one cannot be replaced.
    fn use_edits(&self, context: &Context, new_name: &str, is_static: bool) -> Option<Vec<Edit>> {
        let owner = super::fix_helpers::owner_class(context, self.declaration)?;
        let variable = context.text(self.name);
        let mut edits = Some(Vec::new());
        for node in context.scopes().uses(variable).iter().copied() {
            let Some(found) = &mut edits else { break };
            if !is_use(context, node, &owner, variable) {
                continue;
            }
            match use_edit(context, node, new_name, is_static, &owner) {
                Some(edit) => found.push(edit),
                None => edits = None,
            }
        }
        let mut edits = edits?;
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.0));
        Some(edits)
    }

    /// The method under its new name with the field and the anonymous class around it gone.
    fn unwrapped(&self, new_name: String) -> Fix {
        let own_start = modifiers(self.method).map_or(self.method.start_byte(), |part| part.end_byte());
        let field_start = modifiers(self.declaration).map_or(0, |part| part.end_byte()) + 1;
        let fix = Fix::replace(self.method_name.start_byte(), self.method_name.end_byte(), new_name);
        remove_modifiers(fix, self.declaration, &["final"])
            .and(field_start, own_start, "")
            .and(self.method.end_byte(), self.declaration.end_byte(), "")
    }
}
