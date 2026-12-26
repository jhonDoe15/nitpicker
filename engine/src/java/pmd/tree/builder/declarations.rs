//! Type declarations, and the bodies that hold their members.
mod members;
mod methods;
mod overriding;
mod parameters;
mod variables;

use super::modifiers::visibility;
use super::{Builder, Marks, find, flag, is_code, list, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{ancestor, children};
use crate::java::fields::Fields;
use tree_sitter::Node;

pub const TYPE_DECLARATIONS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Owner {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

impl Owner {
    /// Whether the members are public and static unless they say otherwise.
    fn is_interface(self) -> bool {
        matches!(self, Owner::Interface | Owner::Annotation)
    }
}

/// Where a type is declared: in the file itself, in the body of another type, or in a block of code.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Top,
    Inside(Owner),
    Local,
}

/// The modifiers a type declaration has without writing them.
fn implied(node: Node, owner: Owner, place: Place) -> Vec<&'static str> {
    let mut implied = Vec::new();
    let is_shared = match place {
        Place::Top => false,
        Place::Inside(outer) => outer.is_interface(),
        Place::Local => ancestor(node, TYPE_DECLARATIONS)
            .is_some_and(|around| matches!(around.kind(), "interface_declaration" | "annotation_type_declaration")),
    };
    if is_shared {
        implied.extend(["public", "static"]);
    }
    if owner != Owner::Class && matches!(place, Place::Inside(_)) {
        implied.push("static");
    }
    match owner {
        Owner::Interface | Owner::Annotation => implied.push("abstract"),
        Owner::Enum if !has_constant_with_body(node) => implied.push("final"),
        Owner::Record => implied.push("final"),
        Owner::Enum | Owner::Class => {}
    }
    implied
}

fn has_constant_with_body(node: Node) -> bool {
    let constants = node.field("body").map_or_default(code_children);
    constants
        .iter()
        .any(|constant| constant.kind() == "enum_constant" && constant.field("body").is_some())
}

/// Where a finding on a type declaration is reported: its keyword, or the `@` of an annotation type.
fn keyword(node: Node) -> Option<(usize, usize)> {
    let keyword = children(node)
        .into_iter()
        .find(|part| matches!(part.kind(), "class" | "interface" | "enum" | "record" | "@interface"))?;
    let start = keyword.start_byte();
    let is_annotation = keyword.kind() == "@interface";
    Some((start, if is_annotation { start + 1 } else { keyword.end_byte() }))
}

impl<'t> Builder<'_, 't> {
    pub fn type_declaration(&mut self, parent: u32, node: Node<'t>, place: Place) {
        let (name, owner, body_name) = match node.kind() {
            "interface_declaration" => ("ClassDeclaration", Owner::Interface, "ClassBody"),
            "enum_declaration" => ("EnumDeclaration", Owner::Enum, "EnumBody"),
            "record_declaration" => ("RecordDeclaration", Owner::Record, "RecordBody"),
            "annotation_type_declaration" => ("AnnotationTypeDeclaration", Owner::Annotation, "AnnotationTypeBody"),
            _ => ("ClassDeclaration", Owner::Class, "ClassBody"),
        };
        let id = self.at(parent, name, node);
        let effective = self.modifiers(id, node, &implied(node, owner, place));
        self.type_parameters(id, node);
        if let Some(parameters) = node.field("parameters").filter(|_| owner == Owner::Record) {
            self.record_components(id, parameters);
        }
        self.supertypes(id, node);
        self.node(id).report = keyword(node);
        self.type_names(id, node, place);
        self.type_flags(id, owner, place, &effective);
        let is_local = place == Place::Local;
        self.set(
            id,
            "Visibility",
            text(if is_local { "local" } else { visibility(&effective) }),
        );
        if let Some(body) = node.field("body") {
            self.body(id, body, body_name, owner);
        }
    }

    /// The types after `extends`, `implements` and `permits`.
    fn supertypes(&mut self, parent: u32, node: Node<'t>) {
        for part in children(node) {
            let name = match part.kind() {
                "superclass" | "extends_interfaces" => "ExtendsList",
                "super_interfaces" => "ImplementsList",
                "permits" => "PermitsList",
                _ => continue,
            };
            self.type_list(parent, name, part, find(part, "type_list").unwrap_or(part));
        }
    }

    /// A node for `part` with the types `written` holds.
    fn type_list(&mut self, parent: u32, name: &'static str, part: Node<'t>, written: Node<'t>) {
        let id = self.at(parent, name, part);
        for written in code_children(written) {
            self.ty(id, written);
        }
        self.set_size(id);
    }

    fn type_names(&mut self, id: u32, node: Node<'t>, place: Place) {
        if let Some(name) = node.field("name") {
            self.set(id, "SimpleName", text(self.text(name)));
        }
        let is_numbered = |part: &str| part.starts_with(|first: char| first.is_ascii_digit());
        let known = self.resolver.scope.names.get(&node.id());
        let known = known.filter(|name| place != Place::Local && !name.split('.').any(is_numbered));
        if let Some(canonical) = known {
            self.set(id, "CanonicalName", text(canonical));
            self.set(id, "BinaryName", text(canonical));
        }
        self.set(id, "PackageName", text(&self.resolver.scope.package));
    }

    fn type_flags(&mut self, id: u32, owner: Owner, place: Place, effective: &[&str]) {
        self.set_flags(
            id,
            &[
                ("Interface", owner.is_interface()),
                ("RegularInterface", owner == Owner::Interface),
                ("RegularClass", owner == Owner::Class),
                ("Enum", owner == Owner::Enum),
                ("Record", owner == Owner::Record),
                ("Annotation", owner == Owner::Annotation),
                ("Abstract", effective.contains(&"abstract")),
                ("Static", effective.contains(&"static")),
                ("Final", effective.contains(&"final")),
                ("Local", place == Place::Local),
                ("Anonymous", false),
                ("Nested", matches!(place, Place::Inside(_))),
                ("TopLevel", place == Place::Top),
            ],
        );
    }

    fn body(&mut self, parent: u32, body: Node<'t>, name: &'static str, owner: Owner) {
        let id = self.at(parent, name, body);
        for kid in children(body) {
            match kid.kind() {
                "enum_constant" => self.enum_constant(id, kid),
                "enum_body_declarations" => {
                    // The `;` that ends the constants is no declaration; any later one is.
                    let declared = children(kid);
                    let ended = usize::from(declared.first().is_some_and(|first| first.kind() == ";"));
                    for member in &declared[ended..] {
                        self.body_part(id, *member, owner);
                    }
                }
                _ => self.body_part(id, kid, owner),
            }
        }
        self.set_size(id);
    }

    fn body_part(&mut self, body: u32, node: Node<'t>, owner: Owner) {
        if node.kind() == ";" {
            self.at(body, "EmptyDeclaration", node);
        } else if is_code(node) {
            self.member(body, node, owner);
        }
    }

    fn enum_constant(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "EnumConstant", node);
        self.modifiers(id, node, &["public", "static", "final"]);
        if let Some(name) = node.field("name") {
            self.node(id).report = Some(super::range(name));
            self.set_name(id, self.text(name));
            let marks = Marks {
                is_static: true,
                ..Marks::local("public", true)
            };
            let variable = self.variable(id, name, None, marks);
            self.set(variable, "EnumConstant", flag(true));
        }
        self.set(id, "MethodName", text("new"));
        self.set(id, "Visibility", text("public"));
        if let Some(arguments) = node.field("arguments") {
            self.arguments(id, arguments);
        }
        self.set(id, "AnonymousClass", flag(node.field("body").is_some()));
        if let Some(body) = node.field("body") {
            self.anonymous(id, body, true);
        }
    }

    /// The class a body after an enum constant or a constructor call declares.
    pub fn anonymous(&mut self, parent: u32, body: Node<'t>, is_constant: bool) {
        let id = self.at(parent, "AnonymousClassDeclaration", body);
        let is_static = is_constant || is_in_static_code(body);
        let modifiers = self.modifier_list(id, body.start_byte(), &[]);
        self.set(
            modifiers,
            "EffectiveModifiers",
            list(if is_static { &["static"] } else { &[] }),
        );
        self.set_flags(
            id,
            &[
                ("Anonymous", true),
                ("Interface", false),
                ("RegularClass", false),
                ("Local", false),
                ("Abstract", false),
                ("Static", is_static),
            ],
        );
        self.set(id, "SimpleName", text(""));
        self.set(id, "Visibility", text("anonymous"));
        self.body(id, body, "ClassBody", Owner::Class);
    }
}

fn is_in_static_code(node: Node) -> bool {
    const SCOPES: &[&str] = &[
        "method_declaration",
        "static_initializer",
        "field_declaration",
        "constant_declaration",
        "class_body",
    ];
    ancestor(node, SCOPES).is_some_and(|scope| match scope.kind() {
        "static_initializer" | "constant_declaration" => true,
        "class_body" => false,
        _ => find(scope, "modifiers").is_some_and(|written| find(written, "static").is_some()),
    })
}
