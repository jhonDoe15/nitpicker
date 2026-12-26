//! Names, member accesses and method calls, and what stands before their dot.
use super::super::{Builder, find, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{SourceFile, children, parent};
use crate::java::fields::Fields;
use crate::java::helpers::declarators;
use crate::java::types::expr::Receiver;
use tree_sitter::Node;

/// Whether an expression is assigned to or only read, through the parentheses around it.
pub fn access_type(node: Node) -> &'static str {
    let mut inner = node;
    let mut holder = parent(node);
    while let Some(outer) = holder.filter(|outer| outer.kind() == "parenthesized_expression") {
        inner = outer;
        holder = parent(outer);
    }
    match holder {
        Some(outer) if outer.kind() == "update_expression" => "WRITE",
        Some(outer) if outer.kind() == "assignment_expression" && outer.field("left") == Some(inner) => "WRITE",
        _ => "READ",
    }
}

/// Whether a field of a class around a name is declared with that name, whatever its type: the type index keeps only
/// fields whose type it can write, while PMD binds the name to the field even when the field's type does not resolve.
fn untyped_field(usage: Node, name: &str, file: &SourceFile) -> bool {
    let is_named = |declarator: Node| {
        let written = declarator.field("name");
        written.is_some_and(|written| file.text_of(written) == name)
    };
    std::iter::successors(parent(usage), |node| parent(*node)).any(|node| match node.kind() {
        "class_body" | "interface_body" | "enum_body" | "annotation_type_body" => {
            declared_fields(node).into_iter().any(is_named)
        }
        "record_declaration" => {
            let parameters = node.field("parameters");
            parameters.map_or_default(children).into_iter().any(is_named)
        }
        _ => false,
    })
}

fn declared_fields(body: Node<'_>) -> Vec<Node<'_>> {
    let mut members = children(body);
    let after_constants = members
        .iter()
        .filter(|member| member.kind() == "enum_body_declarations");
    members.extend(after_constants.copied().flat_map(children).collect::<Vec<_>>());
    members.retain(|member| matches!(member.kind(), "field_declaration" | "constant_declaration"));
    members.into_iter().flat_map(declarators).collect()
}

/// Whether dotted text is made of plain identifiers only: `this.x` and `f().x` are values, never a package.
fn is_plain(written: &str) -> bool {
    written.split('.').all(|part| {
        !part.is_empty()
            && !matches!(part, "this" | "super")
            && part.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
    })
}

/// What the text before a dot stands for.
enum Meaning {
    Value,
    Type,
    /// No variable and no known class.
    Unknown,
}

impl<'t> Builder<'_, 't> {
    /// A use of a variable or a field by its name.
    pub fn name_access(&mut self, id: u32, name: Node<'t>, node: Node<'t>) -> u32 {
        self.set_name(id, self.text(name));
        self.set(id, "AccessType", text(access_type(node)));
        id
    }

    pub fn field_access(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let parts = code_children(node);
        let (Some(object), Some(field)) = (parts.first().copied(), parts.last().copied()) else {
            return self.at(parent, "FieldAccess", node);
        };
        if field.kind() == "this" {
            let id = self.at(parent, "ThisExpression", node);
            self.named_type(id, object);
            return id;
        }
        let id = self.at(parent, "FieldAccess", node);
        self.object(id, object, parts.into_iter().find(|part| part.kind() == "super"));
        self.name_access(id, field, node)
    }

    pub fn method_call(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "MethodCall", node);
        if let Some(object) = node.field("object") {
            self.object(id, object, find(node, "super"));
        }
        self.type_arguments(id, node.field("type_arguments"));
        if let Some(arguments) = node.field("arguments") {
            self.arguments(id, arguments);
        }
        let name = node.field("name").map_or_default(|name| self.text(name));
        self.set(id, "MethodName", text(name));
        self.set(id, "Image", text(name));
        id
    }

    pub fn method_reference(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "MethodReference", node);
        let parts = children(node);
        if let Some(first) = parts.first() {
            self.qualifier(id, *first);
        }
        self.type_arguments(id, find(node, "type_arguments"));
        let name = parts.last().map_or_default(|name| self.text(*name));
        self.set(id, "MethodName", text(name));
        self.set(id, "ConstructorReference", flag(name == "new"));
        id
    }

    /// What a member is accessed on; with a `super` after it, the object names the class whose parent is meant.
    fn object(&mut self, parent: u32, object: Node<'t>, keyword: Option<Node<'t>>) {
        if let Some(keyword) = keyword.filter(|keyword| *keyword != object) {
            let (start, end) = (object.start_byte(), keyword.end_byte());
            let qualified = self.open(parent, "SuperExpression", None, start, end);
            self.set_no_constant(qualified);
            self.named_type(qualified, object);
        } else {
            self.qualifier(parent, object);
        }
    }

    pub fn type_expression(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "TypeExpression", node);
        self.set_no_constant(id);
        if matches!(node.kind(), "identifier" | "field_access" | "scoped_identifier") {
            self.named_type(id, node);
        } else {
            self.ty(id, node);
        }
    }

    /// What stands before the dot of a member access: a value, or a type when the name means a class.
    fn qualifier(&mut self, parent: u32, node: Node<'t>) {
        let meaning = match node.kind() {
            "identifier" | "field_access" | "scoped_identifier" => self.meaning(node),
            "generic_type"
            | "array_type"
            | "integral_type"
            | "floating_point_type"
            | "boolean_type"
            | "type_identifier"
            | "scoped_type_identifier" => Meaning::Type,
            _ => Meaning::Value,
        };
        match meaning {
            Meaning::Type => self.type_expression(parent, node),
            Meaning::Value => {
                self.expr(parent, node);
            }
            // PMD cannot classify the name; a dotted one stays one node (`zz.x` in `zz.x.y()`).
            Meaning::Unknown => {
                let id = self.at(parent, "AmbiguousName", node);
                self.set_name(id, &self.joined(node));
                self.set_no_constant(id);
            }
        }
    }

    fn meaning(&mut self, node: Node<'t>) -> Meaning {
        let written = self.joined(node);
        let first = written.split('.').next().unwrap_or_default();
        let is_denied = self.denied.contains(&node.start_byte());
        let receiver = if is_denied { None } else { self.resolver.receiver(node) };
        let is_bound = !is_denied && self.resolver.is_variable(node, first);
        if is_bound && self.resolver.binding(node, first).is_none() {
            self.tentative.push(node.start_byte());
        }
        if !is_bound && !is_denied && untyped_field(node, first, self.file) {
            return Meaning::Value;
        }
        match receiver {
            Some(Receiver::Static(_)) => Meaning::Type,
            Some(Receiver::Value(_)) => Meaning::Value,
            None if is_bound => Meaning::Value,
            None => self.meaning_by_name(node, &written),
        }
    }

    /// What a name means that is no variable and has no type.
    fn meaning_by_name(&self, node: Node<'t>, written: &str) -> Meaning {
        let (first, last) = (written.split('.').next(), written.rsplit('.').next());
        let is_dotted = written.contains('.');
        let is_upper = |part: Option<&str>| part.is_some_and(|part| part.starts_with(char::is_uppercase));
        if !is_dotted && !is_upper(first) {
            return Meaning::Unknown;
        }
        let is_class = || self.resolver.class_name(node, first.unwrap_or_default()).is_some();
        if is_upper(last) && (is_dotted || is_class()) {
            return Meaning::Type;
        }
        if !is_plain(written) || is_class() {
            return Meaning::Value;
        }
        match self.class_prefix(written) {
            Some(prefix) if prefix == written => Meaning::Type,
            Some(_) => Meaning::Value,
            None => Meaning::Unknown,
        }
    }

    /// The longest start of a name, or all of it, that has a dot and is a class of the class path.
    fn class_prefix<'w>(&self, written: &'w str) -> Option<&'w str> {
        std::iter::successors(Some(written), |longer| Some(longer.rsplit_once('.')?.0))
            .take_while(|prefix| prefix.contains('.'))
            .find(|prefix| self.resolver.index.has(prefix))
    }
}
