//! PMD's `UnnecessaryFullyQualifiedName`: a package or class written before a name that already means the same
//! thing without it.
use super::chain::{self, Imports, Tag};
use crate::java::helpers::simple_name;
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::hit_with;
use crate::java::types::expr::Binding;
use crate::java::types::model::flag;

const BODY_DECLARATIONS: &[&str] = &[
    "FieldDeclaration",
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "Initializer",
    "EnumConstant",
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
];

fn qualifier_type(ctx: &Ctx, node: u32) -> Option<u32> {
    ctx.nth(node, 0).filter(|first| ctx.is(*first, "ClassType"))
}

fn package(ctx: &Ctx, node: u32) -> Option<String> {
    let package = ctx.text(node, "PackageQualifier");
    (!package.is_empty()).then_some(package)
}

/// The class a written class type stands for, when the type model knows it.
fn class_of(ctx: &Ctx, imports: &Imports, node: u32) -> Option<String> {
    let index = ctx.machine.resolver.index;
    let simple = ctx.text(node, "SimpleName");
    if let Some(package) = package(ctx, node) {
        let name = format!("{package}.{simple}");
        return index.has(&name).then_some(name);
    }
    if let Some(outer) = qualifier_type(ctx, node) {
        return chain::member_type(ctx, &class_of(ctx, imports, outer)?, &simple);
    }
    let known = ctx
        .type_of(node)
        .map(|kind| kind.erased().name())
        .filter(|name| index.has(name));
    known.or_else(|| {
        let groups = chain::types(ctx, imports, node, &simple);
        groups
            .first()
            .and_then(|first| first.found.first().cloned())
            .filter(|name| index.has(name))
    })
}

/// The nearest node at or above this one that has a place in the source.
fn placed<'t>(ctx: &Ctx<'_, '_, 't>, node: u32) -> Option<tree_sitter::Node<'t>> {
    std::iter::once(node)
        .chain(ctx.ancestors(node))
        .find_map(|at| ctx.tree.nodes[at as usize].source)
}

/// The first scope of PMD's variable chain that has the name, with the classes declaring what it gives;
/// a local variable or parameter counts as `Local`.
fn first_variable(ctx: &Ctx, imports: &Imports, at: u32, name: &str) -> Option<(Tag, Vec<String>)> {
    let source = placed(ctx, at)?;
    let index = ctx.machine.resolver.index;
    match ctx.machine.resolver.binding(source, name)? {
        Binding::Local(_) => Some((Tag::Local, Vec::new())),
        Binding::Field(owner, declaring, _) => {
            let owner = owner.erased().name();
            if chain::enclosing_classes(ctx, at).contains(&owner) {
                let tag = if declaring.name == owner {
                    Tag::Member
                } else {
                    Tag::Inherited
                };
                return Some((tag, vec![declaring.name.clone()]));
            }
            let fields = |containers: Vec<&str>| -> Vec<String> {
                containers
                    .into_iter()
                    .filter_map(|container| index.field(container, name))
                    .filter(|(_, field)| field.flags & flag::STATIC != 0)
                    .map(|(class, _)| class.name.clone())
                    .collect()
            };
            let single = imports
                .single_static
                .iter()
                .filter(|(_, imported)| simple_name(imported) == name)
                .map(|(_, imported)| chain::owner_of(imported))
                .collect();
            let single = fields(single);
            if !single.is_empty() {
                return Some((Tag::Single, single));
            }
            Some((
                Tag::OnDemand,
                fields(
                    imports
                        .on_demand_static
                        .iter()
                        .map(|(_, imported)| imported.as_str())
                        .collect(),
                ),
            ))
        }
    }
}

/// PMD's `typeMeansSame`: why the simple name of a class type means the same class here.
fn type_means_same(ctx: &Ctx, imports: &Imports, node: u32) -> Option<Tag> {
    let class = class_of(ctx, imports, node)?;
    let simple = simple_name(&class).to_string();
    if first_variable(ctx, imports, node, &simple).is_some() {
        return None;
    }
    let groups = chain::types(ctx, imports, node, &simple);
    let first = groups.first()?;
    (first.found.len() == 1 && first.found[0] == class).then_some(first.tag)
}

fn reason(tag: Tag) -> Option<&'static str> {
    Some(match tag {
        Tag::JavaLang => "declared in java.lang",
        Tag::SamePackage | Tag::SameFile => "declared in the same package",
        Tag::Single | Tag::OnDemand => "imported in this file",
        Tag::Inherited => "inherited by an enclosing type",
        Tag::Member | Tag::Enclosing => "declared in an enclosing type",
        Tag::Local | Tag::TypeParam => return None,
    })
}

/// The classes declaring the methods of that name PMD's method chain gives at a call: the classes around it with
/// what they inherit, then the single static imports; or else the on-demand static imports.
fn accessible_methods(ctx: &Ctx, imports: &Imports, call: u32, name: &str) -> Vec<String> {
    let index = ctx.machine.resolver.index;
    let mut found: Vec<(String, Vec<crate::java::types::model::Type>, bool)> = Vec::new();
    let mut static_inner = None;
    for (class, declaration) in chain::enclosing_declarations(ctx, call) {
        let methods = index.methods(&class, name);
        if methods.is_empty() && found.is_empty() {
            continue;
        }
        let inner_static = *static_inner.get_or_insert_with(|| ctx.has_modifier(declaration, "static"));
        let mut level = Vec::new();
        for (owner, method) in methods {
            let shadowed = found.iter().any(|(_, parameters, _)| *parameters == method.parameters);
            if !shadowed && !(inner_static && !found.is_empty() && !method.is_static) {
                level.push((owner.name.clone(), method.parameters.clone(), method.is_static));
            }
        }
        found.extend(level);
    }
    let statics = |containers: Vec<&str>| -> Vec<String> {
        containers
            .into_iter()
            .flat_map(|container| index.methods(container, name))
            .filter(|(_, method)| method.is_static)
            .map(|(class, _)| class.name.clone())
            .collect()
    };
    let single: Vec<&str> = imports
        .single_static
        .iter()
        .filter(|(_, imported)| simple_name(imported) == name)
        .map(|(_, imported)| chain::owner_of(imported))
        .collect();
    let mut owners: Vec<String> = found.into_iter().map(|(owner, _, _)| owner).collect();
    owners.extend(statics(single));
    if owners.is_empty() {
        owners = statics(
            imports
                .on_demand_static
                .iter()
                .map(|(_, imported)| imported.as_str())
                .collect(),
        );
    }
    owners
}

fn method_means_same(ctx: &Ctx, imports: &Imports, call: u32) -> Option<String> {
    let source = ctx.tree.nodes[call as usize].source?;
    let (resolved, _) = ctx.machine.resolver.call_formals(source)?;
    let accessible = accessible_methods(ctx, imports, call, &ctx.method_name(call));
    (!accessible.is_empty() && accessible.iter().all(|owner| *owner == resolved.declaring))
        .then_some(resolved.declaring)
}

/// The field declaration of this file a class and name stand for.
fn declared_field(ctx: &Ctx, class: &str, name: &str) -> Option<u32> {
    let declaration = TYPE_DECLARATIONS
        .iter()
        .flat_map(|kind| ctx.all(kind).iter().copied())
        .find(|declaration| ctx.class_name(*declaration).as_deref() == Some(class))?;
    let body = ctx
        .kids(declaration)
        .iter()
        .copied()
        .find(|kid| ctx.name(*kid).ends_with("Body"))?;
    ctx.kids(body).iter().copied().find(|member| match ctx.name(*member) {
        "EnumConstant" => ctx
            .kid(*member, "VariableId")
            .is_some_and(|variable| ctx.text(variable, "Name") == name),
        "FieldDeclaration" => ctx
            .below(*member)
            .any(|kid| ctx.is(kid, "VariableId") && ctx.text(kid, "Name") == name),
        _ => false,
    })
}

/// PMD's `isForwardReference`: dropping the qualifier would read a static field of the same class before it is
/// declared, while the class is initialised.
fn forward_reference(ctx: &Ctx, access: u32, class: &str, name: &str) -> bool {
    let Some(member) = declared_field(ctx, class, name) else {
        return false;
    };
    if ctx.is(member, "FieldDeclaration") && !ctx.has_modifier(member, "static") {
        return false;
    }
    let Some(enclosing) = ctx
        .ancestors(access)
        .find(|at| BODY_DECLARATIONS.contains(&ctx.name(*at)))
    else {
        return false;
    };
    let initialising = match ctx.name(enclosing) {
        "FieldDeclaration" => ctx.has_modifier(enclosing, "static"),
        "Initializer" => ctx.flag(enclosing, "Static"),
        "EnumConstant" => true,
        _ => false,
    };
    if !initialising || ctx.parent(enclosing) != ctx.parent(member) {
        return false;
    }
    let body = ctx.parent(member).map(|body| ctx.kids(body)).unwrap_or_default();
    let position = |node: u32| body.iter().position(|kid| *kid == node);
    position(enclosing) <= position(member)
}

fn field_means_same(ctx: &Ctx, imports: &Imports, access: u32, class: &str) -> Option<(Tag, String)> {
    let name = ctx.text(access, "Name");
    let (declaring, _) = ctx.machine.resolver.index.field(class, &name)?;
    let (tag, found) = first_variable(ctx, imports, access, &name)?;
    let same = found.len() == 1 && found[0] == declaring.name && !matches!(tag, Tag::Local);
    same.then(|| (tag, declaring.name.clone()))
}

fn member_name(declaring: &str, qualifier: &str, name: &str) -> String {
    if declaring != qualifier {
        format!("{}::{name}", simple_name(declaring))
    } else {
        name.to_string()
    }
}

fn written_qualifier(ctx: &Ctx, imports: &Imports, deepest: u32, next: u32, last: bool) -> String {
    let mut written = String::new();
    if package(ctx, deepest).is_some() {
        let class = class_of(ctx, imports, deepest).unwrap_or_default();
        let info = ctx.machine.resolver.index.get(&class);
        written.push_str(
            &info
                .map(|info| info.package.clone())
                .unwrap_or_else(|| package(ctx, deepest).unwrap_or_default()),
        );
    }
    let mut at = deepest;
    while at != next {
        written.push('.');
        written.push_str(&ctx.text(at, "SimpleName"));
        let Some(parent) = ctx.parent(at) else { break };
        at = parent;
    }
    if last {
        if written.is_empty() {
            return ctx.text(next, "SimpleName");
        }
        written.push('.');
        written.push_str(&ctx.text(next, "SimpleName"));
    }
    written
}

fn irrelevant(ctx: &Ctx, node: u32) -> bool {
    ctx.kid(node, "TypeArguments").is_none() && ctx.kid(node, "Annotation").is_none()
}

fn visit(ctx: &Ctx, imports: &Imports, deepest: u32, out: &mut Vec<Hit>) {
    let mut next = deepest;
    let mut best = package(ctx, deepest).and_then(|_| type_means_same(ctx, imports, deepest));
    while best.is_some() && irrelevant(ctx, next) {
        let Some(parent) = ctx.parent(next).filter(|parent| ctx.is(*parent, "ClassType")) else {
            break;
        };
        let Some(reason) = type_means_same(ctx, imports, parent) else {
            break;
        };
        best = Some(reason);
        next = parent;
    }
    let holder = ctx
        .parent(next)
        .filter(|holder| ctx.is(*holder, "TypeExpression"))
        .and_then(|holder| ctx.parent(holder));
    if let Some(holder) = holder {
        let qualifier = class_of(ctx, imports, next).unwrap_or_default();
        if ctx.is(holder, "MethodCall")
            && ctx.property_flag("reportStaticMethods", true)
            && ctx.kid(holder, "TypeArguments").is_none()
        {
            if let Some(declaring) = method_means_same(ctx, imports, holder) {
                let simple = member_name(&declaring, &qualifier, &ctx.method_name(holder));
                let written = written_qualifier(ctx, imports, deepest, next, true);
                out.push(hit_with(next, &[&written, &simple, ""]));
                return;
            }
        } else if ctx.is(holder, "FieldAccess") && ctx.property_flag("reportStaticFields", true) {
            let name = ctx.text(holder, "Name");
            if let Some((tag, declaring)) = field_means_same(ctx, imports, holder, &qualifier) {
                if !forward_reference(ctx, holder, &declaring, &name) {
                    if let Some(reason) = reason(tag) {
                        let simple = member_name(&declaring, &qualifier, &name);
                        let written = written_qualifier(ctx, imports, deepest, next, true);
                        out.push(hit_with(
                            next,
                            &[&written, &simple, &format!(" because it is {reason}")],
                        ));
                        return;
                    }
                }
            }
        }
    }
    if let Some(reason) = best.and_then(reason) {
        let written = written_qualifier(ctx, imports, deepest, next, false);
        out.push(hit_with(
            next,
            &[
                &written,
                &ctx.text(next, "SimpleName"),
                &format!(" because it is {reason}"),
            ],
        ));
    }
}

pub fn unnecessary_fully_qualified_name(ctx: &Ctx, out: &mut Vec<Hit>) {
    let imports = Imports::of(ctx);
    for &node in ctx.all("ClassType") {
        if qualifier_type(ctx, node).is_none() {
            visit(ctx, &imports, node, out);
        }
    }
}
