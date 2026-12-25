use super::members::{Owner, field_names, member, parameter_names};
use crate::context::{FileUnits, Type, TypeKind, Visibility};
use crate::engine::source::{SourceFile, named_children};
use crate::java::helpers::has_modifier;
use tree_sitter::Node;

const THROWABLES: &[&str] = &["Exception", "Error", "Throwable"];

pub fn of(file: &SourceFile, relative: &str) -> FileUnits {
    let root = file.tree.root_node();
    let mut units = FileUnits {
        file: relative.to_string(),
        package: String::new(),
        types: Vec::new(),
    };
    for child in named_children(root) {
        if child.kind() == "package_declaration" {
            units.package = named_children(child)
                .into_iter()
                .find(|part| matches!(part.kind(), "scoped_identifier" | "identifier"))
                .map(|name| file.text_of(name).split_whitespace().collect())
                .unwrap_or_default();
        } else if let Some(kind) = type_kind(child) {
            let visibility = if has_modifier(child, "public") {
                Visibility::Exported
            } else {
                Visibility::Module
            };
            add_type(file, child, kind, visibility, &mut units.types);
        }
    }
    units
}

fn type_kind(node: Node) -> Option<TypeKind> {
    Some(match node.kind() {
        "class_declaration" => TypeKind::Class,
        "interface_declaration" => TypeKind::Interface,
        "enum_declaration" => TypeKind::Enum,
        "record_declaration" => TypeKind::Record,
        "annotation_type_declaration" => TypeKind::Annotation,
        _ => return None,
    })
}

fn throwable(file: &SourceFile, declaration: Node) -> bool {
    declaration.child_by_field_name("superclass").is_some_and(|superclass| {
        let name = file.text_of(superclass).trim_start_matches("extends").trim();
        let simple = name
            .split('<')
            .next()
            .unwrap_or(name)
            .rsplit('.')
            .next()
            .unwrap_or(name);
        THROWABLES.iter().any(|suffix| simple.ends_with(suffix))
    })
}

fn head_name(file: &SourceFile, node: Node) -> Option<String> {
    match node.kind() {
        "type_identifier" => Some(file.text_of(node).to_string()),
        "generic_type" => node.named_child(0).and_then(|base| head_name(file, base)),
        "scoped_type_identifier" => named_children(node)
            .into_iter()
            .last()
            .and_then(|last| head_name(file, last)),
        _ => None,
    }
}

fn supertypes(file: &SourceFile, declaration: Node) -> Vec<String> {
    named_children(declaration)
        .into_iter()
        .filter(|clause| matches!(clause.kind(), "superclass" | "super_interfaces" | "extends_interfaces"))
        .flat_map(|clause| {
            named_children(clause).into_iter().flat_map(|part| {
                if part.kind() == "type_list" {
                    named_children(part)
                } else {
                    vec![part]
                }
            })
        })
        .filter_map(|listed| head_name(file, listed))
        .collect()
}

pub fn member_visibility(owner: Visibility, in_interface: bool, declaration: Node) -> Visibility {
    if has_modifier(declaration, "private") {
        return Visibility::Hidden;
    }
    let open = in_interface || has_modifier(declaration, "public") || has_modifier(declaration, "protected");
    match owner {
        Visibility::Exported if open => Visibility::Exported,
        Visibility::Hidden => Visibility::Hidden,
        _ => Visibility::Module,
    }
}

fn add_type(file: &SourceFile, declaration: Node, kind: TypeKind, visibility: Visibility, out: &mut Vec<Type>) {
    let name = declaration
        .child_by_field_name("name")
        .map_or_else(String::new, |name| file.text_of(name).to_string());
    let data = matches!(kind, TypeKind::Enum | TypeKind::Record | TypeKind::Annotation) || throwable(file, declaration);
    let supertypes = supertypes(file, declaration);
    let mut unit = Type {
        name,
        kind,
        line: file.line(declaration),
        visibility,
        data,
        supertypes,
        members: Vec::new(),
    };
    let mut nested = Vec::new();
    if let Some(body) = declaration.child_by_field_name("body") {
        let items = body_items(body);
        let mut fields = field_names(file, &items);
        let components = if kind == TypeKind::Record {
            parameter_names(file, declaration)
        } else {
            Vec::new()
        };
        fields.extend(components.iter().map(|name| name.to_string()));
        let in_interface = matches!(kind, TypeKind::Interface | TypeKind::Annotation);
        let owner = Owner {
            visibility,
            in_interface,
            fields: &fields,
            components: components.len(),
        };
        for item in items {
            if let Some(kind) = type_kind(item) {
                let inner = member_visibility(visibility, in_interface, item);
                nested.push((item, kind, inner));
            } else {
                unit.members.extend(member(file, item, &owner));
            }
        }
    }
    out.push(unit);
    for (item, kind, inner) in nested {
        add_type(file, item, kind, inner, out);
    }
}

fn body_items(body: Node) -> Vec<Node> {
    named_children(body).into_iter().flat_map(spread).collect()
}

fn spread(item: Node) -> Vec<Node> {
    match item.kind() {
        "enum_body_declarations" => named_children(item),
        "enum_constant" => item.child_by_field_name("body").map(named_children).unwrap_or_default(),
        _ => vec![item],
    }
}
