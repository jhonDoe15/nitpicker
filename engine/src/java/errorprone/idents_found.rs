//! The variables that `FindIdentifiers.findAllIdents` collects: locals, fields with their access, and static imports.
use super::Context;
use super::finals::considered_final;
use super::hierarchy::closure;
use super::idents::{class_body, is_class_tree};
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::flag;
use tree_sitter::Node;

pub(super) enum Kind {
    /// A local, parameter or binding: the method that owns it, if any.
    Local(Option<usize>),
    Field {
        owner: String,
        is_static: bool,
        is_private: bool,
        public_or_protected: bool,
        package: String,
    },
    Always,
}

pub(super) struct Var {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) final_local: bool,
}

impl Var {
    pub(super) fn local(context: &Context, name: Node, declaration: Node) -> Var {
        let owner = std::iter::successors(parent(declaration), |at| parent(*at))
            .find(|at| {
                matches!(
                    at.kind(),
                    "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
                ) || is_class_tree(*at)
            })
            .filter(|at| !is_class_tree(*at))
            .map(|at| at.id());
        let final_local = considered_final(context, name);
        Var {
            name: context.text(name).to_string(),
            kind: Kind::Local(owner),
            final_local,
        }
    }
}

pub(super) fn names_of(declaration: Node<'_>) -> Vec<Node<'_>> {
    match declaration.kind() {
        "local_variable_declaration" | "field_declaration" | "constant_declaration" => declarators(declaration)
            .into_iter()
            .filter_map(|part| part.child_by_field_name("name"))
            .collect(),
        "formal_parameter" | "spread_parameter" | "catch_formal_parameter" | "resource" | "enhanced_for_statement" => {
            let named = declaration.child_by_field_name("name").or_else(|| {
                named_children(declaration)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                    .find_map(|part| part.child_by_field_name("name"))
            });
            named.into_iter().collect()
        }
        _ => Vec::new(),
    }
}

pub(super) fn add_locals(context: &Context, declaration: Node, out: &mut Vec<Var>) {
    for name in names_of(declaration) {
        out.push(Var::local(context, name, declaration));
    }
}

pub(super) fn add_fields(context: &Context, class: Node, prev: Node, out: &mut Vec<Var>) {
    let Some(owner) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let own_field = |name: Node, access: Access| Var {
        name: context.text(name).to_string(),
        kind: Kind::Field {
            owner: owner.clone(),
            is_static: access.is_static,
            is_private: access.is_private,
            public_or_protected: access.public_or_protected,
            package: context.resolver.scope.package.clone(),
        },
        final_local: true,
    };
    let components = class
        .child_by_field_name("parameters")
        .filter(|_| class.kind() == "record_declaration");
    let components = components.map_or_default(named_children).into_iter();
    let names = components
        .filter(|part| part.kind() == "formal_parameter")
        .filter_map(|component| component.child_by_field_name("name"));
    out.extend(names.map(|name| own_field(name, COMPONENT)));
    let Some(body) = class_body(class) else { return };
    let members = named_children(body).into_iter().flat_map(|part| match part.kind() {
        "enum_body_declarations" => named_children(part),
        _ => vec![part],
    });
    let in_interface = matches!(class.kind(), "interface_declaration" | "annotation_type_declaration");
    for member in members.take_while(|member| member.id() != prev.id()) {
        match member.kind() {
            "enum_constant" => {
                let name = member.child_by_field_name("name");
                out.extend(name.map(|name| own_field(name, CONSTANT)));
            }
            "field_declaration" | "constant_declaration" => {
                let is = |modifier: &str| has_modifier(member, modifier);
                let is_static = in_interface || member.kind() == "constant_declaration" || is("static");
                let access = Access {
                    is_static,
                    is_private: is("private"),
                    public_or_protected: in_interface || is("public") || is("protected"),
                };
                out.extend(names_of(member).into_iter().map(|name| own_field(name, access)));
            }
            _ => {}
        }
    }
    add_inherited_fields(context.resolver.index, owner, out);
}

fn add_inherited_fields(index: &TypeIndex, class: &str, out: &mut Vec<Var>) {
    for above in closure(index, class) {
        let Some(info) = index.get(&above) else { continue };
        out.extend(info.fields.iter().map(|field| Var {
            name: field.name.clone(),
            kind: Kind::Field {
                owner: above.clone(),
                is_static: field.flags & flag::STATIC != 0,
                is_private: field.is_private,
                public_or_protected: field.flags & (flag::PUBLIC | flag::PROTECTED) != 0,
                package: info.package.clone(),
            },
            final_local: true,
        }));
    }
}

pub(super) fn static_imports(context: &Context, root: Node, out: &mut Vec<Var>) {
    let index = context.resolver.index;
    for import in children(root)
        .into_iter()
        .filter(|part| part.kind() == "import_declaration")
    {
        if !children(import).iter().any(|part| part.kind() == "static")
            || children(import).iter().any(|part| part.kind() == "asterisk")
        {
            continue;
        }
        let Some(path) = named_children(import)
            .into_iter()
            .find(|part| part.kind() == "scoped_identifier")
        else {
            continue;
        };
        let (Some(scope), Some(name)) = (path.child_by_field_name("scope"), path.child_by_field_name("name")) else {
            continue;
        };
        let (class, name) = (context.text(scope).to_string(), context.text(name));
        let Some(owner) = index.get(&class).map(|info| info.name.clone()) else {
            continue;
        };
        for searched in std::iter::once(owner.clone()).chain(closure(index, &owner)) {
            let Some(info) = index.get(&searched) else { continue };
            for field in info.fields.iter().filter(|field| field.name == name) {
                let public_or_protected = field.flags & (flag::PUBLIC | flag::PROTECTED) != 0;
                out.push(Var {
                    name: field.name.clone(),
                    kind: Kind::Field {
                        owner: searched.clone(),
                        is_static: field.flags & flag::STATIC != 0,
                        is_private: field.is_private,
                        public_or_protected,
                        package: info.package.clone(),
                    },
                    final_local: true,
                });
            }
        }
    }
}

/// How a field is declared.
#[derive(Clone, Copy)]
struct Access {
    is_static: bool,
    is_private: bool,
    public_or_protected: bool,
}

/// The field of a record component.
const COMPONENT: Access = Access {
    is_static: false,
    is_private: true,
    public_or_protected: false,
};

/// The field of an enum constant.
const CONSTANT: Access = Access {
    is_static: true,
    is_private: false,
    public_or_protected: true,
};
