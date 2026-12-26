//! Checks on imports: static imports of types, and imports of names that read badly without their class.
use super::Context;
use super::fixes::Fix;
use super::override_checks::outermost_name;
use super::qualify::qualify;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, parent, walk};
use crate::java::types::expr::Binding;
use crate::java::types::model::flag;
use tree_sitter::Node;

#[derive(Clone)]
pub(super) struct Member {
    pub(super) owner: String,
    pub(super) class: bool,
}

fn lookup(context: &Context, class: &str, name: &str, package: &str, methods_seen: bool, out: &mut Vec<Member>) {
    let index = context.resolver.index;
    let Some(info) = index.get(class) else { return };
    let inherited = out.len();
    if let Some(parent) = &info.superclass {
        lookup(context, parent, name, package, methods_seen, out);
    }
    for interface in &info.interfaces {
        lookup(context, interface, name, package, false, out);
    }
    let visible = |public: bool, private: bool| !private && (public || info.package == package);
    let methods = methods_seen
        && info.methods.iter().any(|method| {
            method.name == name && method.is_static && visible(method.flags & flag::PUBLIC != 0, method.is_private)
        });
    let fields = info.fields.iter().any(|field| {
        field.name == name
            && field.flags & flag::STATIC != 0
            && visible(field.flags & flag::PUBLIC != 0 || info.is_interface, field.is_private)
    });
    if methods || fields {
        out.push(Member {
            owner: class.to_string(),
            class: false,
        });
    }
    let nested = format!("{class}.{name}");
    if let Some(inner) = index.get(&nested) {
        // A member class hides the member classes of that name it would inherit, private or not.
        let mut at = inherited;
        while at < out.len() {
            if out[at].class {
                out.remove(at);
            } else {
                at += 1;
            }
        }
        if inner.flags & flag::PRIVATE == 0 {
            out.push(Member {
                owner: nested,
                class: true,
            });
        }
    }
}

pub(super) struct StaticImport {
    pub(super) name: String,
    pub(super) members: Vec<Member>,
}

pub(super) fn static_import(context: &Context, declaration: Node) -> Option<StaticImport> {
    let parts = children(declaration);
    if !parts.iter().any(|part| part.kind() == "static") || parts.iter().any(|part| part.kind() == "asterisk") {
        return None;
    }
    let path = parts.iter().find(|part| part.kind() == "scoped_identifier")?;
    let (owner, name) = context.text(*path).rsplit_once('.')?;
    let owner = context.resolver.class_name(declaration, owner)?;
    context.resolver.index.get(&owner)?;
    let mut members = Vec::new();
    lookup(
        context,
        &owner,
        name,
        &context.resolver.scope.package,
        true,
        &mut members,
    );
    // A member reached along two paths (an interface both a class and its superclass implement) is one member.
    let mut seen = std::collections::HashSet::new();
    members.retain(|member| seen.insert((member.owner.clone(), member.class)));
    (!members.is_empty()).then(|| StaticImport {
        name: name.to_string(),
        members,
    })
}

pub fn unnecessary_static_import(context: &Context, node: Node) {
    if node.tag() != "import_declaration" {
        return;
    }
    let Some(found) = static_import(context, node) else {
        return;
    };
    if let [only] = found.members.as_slice()
        && only.class
    {
        let fix = Fix::replace(node.start_byte(), node.end_byte(), format!("import {};", only.owner));
        context.report_fixed(
            "UnnecessaryStaticImport",
            node,
            node.start_byte(),
            "Using static imports for types is unnecessary",
            &[fix],
        );
    }
}

const BAD_NESTED_CLASSES: [&str; 10] = [
    "Builder",
    "BuilderFactory",
    "Callback",
    "Class",
    "Enum",
    "Factory",
    "Type",
    "Key",
    "Id",
    "Provider",
];
const BAD_STATIC_IDENTIFIERS: [&str; 11] = [
    "INSTANCE",
    "builder",
    "copyOf",
    "create",
    "from",
    "getDefaultInstance",
    "newBuilder",
    "newInstance",
    "of",
    "valueOf",
    "values",
];

fn in_imports(node: Node) -> bool {
    ancestor(node, &["import_declaration"]).is_some()
}
fn type_usage(context: &Context, node: Node, name: &str, full: &str) -> bool {
    if node.kind() != "type_identifier" && node.kind() != "identifier" || context.text(node) != name || in_imports(node)
    {
        return false;
    }
    if let Some(above) = parent(node) {
        if matches!(above.kind(), "scoped_type_identifier" | "scoped_identifier")
            && above.child(0).is_some_and(|first| first.id() != node.id())
        {
            return false;
        }
        if above.kind() == "field_access"
            && above
                .child_by_field_name("field")
                .is_some_and(|field| field.id() == node.id())
        {
            return false;
        }
        if above.kind() == "method_invocation"
            && above
                .child_by_field_name("name")
                .is_some_and(|field| field.id() == node.id())
        {
            return false;
        }
        if node.kind() == "identifier"
            && !matches!(
                above.kind(),
                "method_invocation"
                    | "field_access"
                    | "annotation"
                    | "marker_annotation"
                    | "scoped_identifier"
                    | "method_reference"
            )
        {
            return false;
        }
    }
    context.resolver.class_name(node, name).as_deref() == Some(full)
}

fn member_usage(context: &Context, node: Node, import: &StaticImport) -> bool {
    if node.kind() != "identifier" || context.text(node) != import.name || in_imports_or_declaring(node) {
        return false;
    }
    let Some(above) = parent(node) else { return false };
    let unbound = || match context.resolver.binding(node, &import.name) {
        None => !context.resolver.is_variable(node, &import.name),
        Some(Binding::Field(_, declaring, _)) => import
            .members
            .iter()
            .any(|member| !member.class && member.owner == declaring.name),
        Some(_) => false,
    };
    let field_of = |field: &str| {
        above
            .child_by_field_name(field)
            .is_some_and(|part| part.id() == node.id())
    };
    match above.kind() {
        "method_invocation" | "field_access" if field_of("object") => unbound(),
        "method_invocation" => {
            above
                .child_by_field_name("name")
                .is_some_and(|name| name.id() == node.id())
                && above.child_by_field_name("object").is_none()
                && context.resolver.resolve_call(above).is_some_and(|call| {
                    import.members.iter().any(|member| {
                        member.owner == call.declaring
                            || context.resolver.index.is_subtype(&call.declaring, &member.owner)
                    })
                })
        }
        "switch_label" => false,
        "variable_declarator" => field_of("value") && unbound(),
        "field_access" | "scoped_identifier" | "formal_parameter" | "method_declaration" | "annotation"
        | "marker_annotation" | "method_reference" => false,
        _ => unbound(),
    }
}

fn in_imports_or_declaring(node: Node) -> bool {
    in_imports(node)
        || parent(node).is_some_and(|above| {
            matches!(
                above.kind(),
                "enum_constant" | "label" | "labeled_statement" | "continue_statement" | "break_statement"
            )
        })
}

/// What an import that BadImport asks about names, and the class to write before it.
struct BadImport {
    imported: Imported,
    enclosing: String,
}

enum Imported {
    Class { name: String, full: String },
    Members(StaticImport),
}

impl BadImport {
    fn of(context: &Context, declaration: Node) -> Option<Self> {
        let parts = children(declaration);
        if parts.iter().any(|part| part.kind() == "asterisk") {
            return None;
        }
        let path = *parts.iter().find(|part| part.kind() == "scoped_identifier")?;
        let (owner, name) = context.text(path).rsplit_once('.')?;
        if !parts.iter().any(|part| part.kind() == "static") {
            return Self::nested_class(context, declaration, owner, name);
        }
        let found = static_import(context, declaration)?;
        let is_class = matches!(found.members.as_slice(), [only] if only.class);
        if is_class || !BAD_STATIC_IDENTIFIERS.contains(&name) {
            return None;
        }
        Some(Self {
            enclosing: found.members[0].owner.clone(),
            imported: Imported::Members(found),
        })
    }

    fn nested_class(context: &Context, declaration: Node, owner: &str, name: &str) -> Option<Self> {
        if !BAD_NESTED_CLASSES.contains(&name) {
            return None;
        }
        let (resolver, index) = (context.resolver, context.resolver.index);
        let full = resolver.class_name(declaration, &format!("{owner}.{name}"))?;
        index.get(&full)?;
        let enclosing = resolver.class_name(declaration, owner)?;
        let is_nested = index.has(&enclosing) && enclosing != full && full.starts_with(&format!("{enclosing}."));
        is_nested.then(|| Self {
            imported: Imported::Class {
                name: name.to_string(),
                full,
            },
            enclosing,
        })
    }

    /// Whether the import names a class of this file, or a protobuf message.
    fn is_accepted(&self, context: &Context) -> bool {
        let index = context.resolver.index;
        let class = match &self.imported {
            Imported::Class { full, .. } if index.is_subtype(full, "com.google.protobuf.MessageLite") => return true,
            Imported::Class { full, .. } => full,
            Imported::Members(_) => &self.enclosing,
        };
        let outermost = outermost_name(index, class);
        children(context.file.tree.root_node())
            .into_iter()
            .filter(|part| part.kind() == "annotation_type_declaration" || CLASSES.contains(&part.kind()))
            .any(|part| context.resolver.scope.names.get(&part.id()) == Some(&outermost))
    }

    fn is_use(&self, context: &Context, part: Node) -> bool {
        match &self.imported {
            Imported::Class { name, full } => type_usage(context, part, name, full),
            Imported::Members(found) => member_usage(context, part, found),
        }
    }
}

const CLASSES: [&str; 4] = [
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
];

/// The first member of the file's first class, from where a qualified name is spelled.
fn first_member<'t>(context: &'t Context) -> Option<Node<'t>> {
    children(context.file.tree.root_node())
        .into_iter()
        .find(|part| CLASSES.contains(&part.kind()))?
        .child_by_field_name("body")?
        .named_child(0)
}

pub fn bad_import(context: &Context, node: Node) {
    if node.tag() != "import_declaration" {
        return;
    }
    let Some(import) = BadImport::of(context, node).filter(|import| !import.is_accepted(context)) else {
        return;
    };
    let mut uses = Vec::new();
    walk(context.file.tree.root_node(), |part| {
        if import.is_use(context, part) && !context.suppressed("BadImport", part) {
            uses.push(part);
        }
    });
    let Some(first) = uses.first().copied() else { return };
    let anchor = first_member(context).unwrap_or(node);
    let replacement = format!("{}.", qualify(context, anchor, &import.enclosing));
    let message = format!(
        "Importing nested classes/static methods/static fields with commonly-used names can make code harder to read, because it may not be clear from the context exactly which type is being referred to. Qualifying the name with that of the containing class can make the code clearer. Here we recommend using qualified class: {replacement}"
    );
    let fix = uses.iter().fold(Fix::new().with_imports(), |fix, part| {
        fix.insert(part.start_byte(), replacement.as_str())
    });
    context.report_fixed("BadImport", first, first.start_byte(), &message, &[fix]);
}
