//! PMD's shadow chain for type names: the scopes a simple type name is looked up in, innermost first, each with
//! the classes it gives for the name.
use crate::java::helpers::simple_name;
use crate::java::pmd::coded::ctx::{Ctx, TYPE_DECLARATIONS};
use crate::java::types::model::flag;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tag {
    Local,
    TypeParam,
    Member,
    Inherited,
    Enclosing,
    SameFile,
    Single,
    SamePackage,
    JavaLang,
    OnDemand,
}

pub struct Group {
    pub tag: Tag,
    pub found: Vec<String>,
}

pub struct Imports {
    pub package: String,
    pub single: Vec<(u32, String)>,
    pub single_static: Vec<(u32, String)>,
    pub on_demand: Vec<(u32, String)>,
    pub on_demand_static: Vec<(u32, String)>,
}

impl Imports {
    pub fn of(ctx: &Ctx) -> Imports {
        let mut imports = Imports {
            package: ctx
                .all("CompilationUnit")
                .first()
                .map_or_default(|unit| ctx.text(*unit, "PackageName")),
            single: Vec::new(),
            single_static: Vec::new(),
            on_demand: Vec::new(),
            on_demand_static: Vec::new(),
        };
        for &import in ctx.all("ImportDeclaration") {
            let name = ctx.text(import, "ImportedName");
            let list = match (ctx.flag(import, "Static"), ctx.flag(import, "ImportOnDemand")) {
                (false, false) => &mut imports.single,
                (true, false) => &mut imports.single_static,
                (false, true) => &mut imports.on_demand,
                (true, true) => &mut imports.on_demand_static,
            };
            list.push((import, name));
        }
        imports
    }
}

pub fn owner_of(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(owner, _)| owner)
}

/// The member classes named `name` that a class inherits from its supertypes, private ones left out.
pub fn inherited_types(ctx: &Ctx, class: &str, name: &str) -> Vec<String> {
    let index = ctx.machine.resolver.index;
    let mut found = Vec::new();
    let package = index.get(class).map(|info| info.package.clone());
    for ancestor in index.lineage(class).iter().skip(1) {
        let nested = format!("{ancestor}.{name}");
        let hidden = index.get(&nested).is_some_and(|info| {
            let open = info.is_interface || info.flags & (flag::PUBLIC | flag::PROTECTED) != 0;
            info.flags & flag::PRIVATE != 0
                || (!open && package.as_ref().is_some_and(|package| *package != info.package))
        });
        if index.has(&nested) && !hidden && !found.contains(&nested) {
            found.push(nested);
        }
    }
    found
}

/// The member class `name` of a class, its own or inherited.
pub fn member_type(ctx: &Ctx, class: &str, name: &str) -> Option<String> {
    let index = ctx.machine.resolver.index;
    let own = format!("{class}.{name}");
    if index.has(&own) {
        return Some(own);
    }
    inherited_types(ctx, class, name).into_iter().next()
}

fn declared_name(ctx: &Ctx, declaration: u32) -> String {
    ctx.text(declaration, "SimpleName")
}

fn type_parameters(ctx: &Ctx, owner: u32, name: &str) -> Vec<String> {
    let Some(list) = ctx.kid(owner, "TypeParameters") else {
        return Vec::new();
    };
    ctx.kids_named(list, "TypeParameter")
        .filter(|parameter| ctx.text(*parameter, "Name") == name)
        .map(|_| name.to_string())
        .collect()
}

fn push(groups: &mut Vec<Group>, tag: Tag, found: Vec<String>) {
    if !found.is_empty() {
        groups.push(Group { tag, found });
    }
}

fn body_of(ctx: &Ctx, declaration: u32) -> Option<u32> {
    ctx.kids(declaration)
        .iter()
        .copied()
        .find(|kid| ctx.name(*kid).ends_with("Body"))
}

/// The scopes of a class body for a name: type parameters, member classes, inherited member classes, the class.
fn class_body(ctx: &Ctx, declaration: u32, name: &str, groups: &mut Vec<Group>) {
    let class = ctx.class_name(declaration).unwrap_or_default();
    push(groups, Tag::TypeParam, type_parameters(ctx, declaration, name));
    let members = body_of(ctx, declaration).map(|body| {
        ctx.kids(body)
            .iter()
            .copied()
            .filter(|kid| TYPE_DECLARATIONS.contains(&ctx.name(*kid)) && declared_name(ctx, *kid) == name)
            .filter_map(|kid| ctx.class_name(kid))
            .collect()
    });
    push(groups, Tag::Member, members.unwrap_or_default());
    push(groups, Tag::Inherited, inherited_types(ctx, &class, name));
    if !ctx.is(declaration, "AnonymousClassDeclaration") && declared_name(ctx, declaration) == name {
        push(groups, Tag::Enclosing, vec![class]);
    }
}

fn local_classes(ctx: &Ctx, block: u32, inner: u32, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    for &statement in ctx.kids(block).iter().rev().filter(|statement| **statement <= inner) {
        if !ctx.is(statement, "LocalClassStatement") {
            continue;
        }
        let declared = ctx
            .kids(statement)
            .iter()
            .copied()
            .find(|kid| TYPE_DECLARATIONS.contains(&ctx.name(*kid)));
        if let Some(declaration) = declared.filter(|declaration| declared_name(ctx, *declaration) == name) {
            found.extend(ctx.class_name(declaration));
            break;
        }
    }
    found
}

/// The scopes PMD looks a simple type name up in at a node, innermost first.
pub fn types(ctx: &Ctx, imports: &Imports, at: u32, name: &str) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut inner = at;
    for holder in ctx.ancestors(at) {
        match ctx.name(holder) {
            "Block" | "SwitchFallthroughBranch" => {
                push(&mut groups, Tag::Local, local_classes(ctx, holder, inner, name));
            }
            "MethodDeclaration" | "ConstructorDeclaration" if !ctx.is(inner, "ModifierList") => {
                push(&mut groups, Tag::TypeParam, type_parameters(ctx, holder, name));
            }
            kind if !TYPE_DECLARATIONS.contains(&kind) || ctx.is(inner, "ModifierList") => {}
            _ if ctx.name(inner).ends_with("Body") => class_body(ctx, holder, name, &mut groups),
            _ => class_header(ctx, holder, name, &mut groups),
        }
        inner = holder;
    }
    file_types(ctx, imports, name, &mut groups);
    groups
}

/// The scopes of a class for a name in its header: its type parameters and the class itself.
fn class_header(ctx: &Ctx, declaration: u32, name: &str, groups: &mut Vec<Group>) {
    push(groups, Tag::TypeParam, type_parameters(ctx, declaration, name));
    if declared_name(ctx, declaration) == name {
        push(groups, Tag::Member, ctx.class_name(declaration).into_iter().collect());
    }
}

/// The file-level scopes for a type name: types of the file, imports, the package, `java.lang`.
pub fn file_types(ctx: &Ctx, imports: &Imports, name: &str, groups: &mut Vec<Group>) {
    let index = ctx.machine.resolver.index;
    let unit = ctx.all("CompilationUnit").first().copied();
    let in_file: Vec<String> = unit.map_or_default(|unit| {
        ctx.kids(unit)
            .iter()
            .copied()
            .filter(|kid| TYPE_DECLARATIONS.contains(&ctx.name(*kid)) && declared_name(ctx, *kid) == name)
            .filter_map(|kid| ctx.class_name(kid))
            .collect()
    });
    push(groups, Tag::SameFile, in_file);
    let statics = imports
        .single_static
        .iter()
        .filter(|(_, imported)| simple_name(imported) == name)
        .filter_map(|(_, imported)| member_type(ctx, owner_of(imported), name))
        .collect();
    push(groups, Tag::Single, statics);
    let singles = imports
        .single
        .iter()
        .filter(|(_, imported)| simple_name(imported) == name)
        .map(|(_, imported)| imported.clone())
        .collect();
    push(groups, Tag::Single, singles);
    let local = if imports.package.is_empty() {
        name.to_string()
    } else {
        format!("{}.{name}", imports.package)
    };
    push(
        groups,
        Tag::SamePackage,
        if index.has(&local) { vec![local] } else { Vec::new() },
    );
    let lang = format!("java.lang.{name}");
    push(
        groups,
        Tag::JavaLang,
        if index.has(&lang) { vec![lang] } else { Vec::new() },
    );
    let mut wide: Vec<String> = Vec::new();
    for (_, imported) in &imports.on_demand {
        let candidate = format!("{imported}.{name}");
        if index.has(&candidate) && importable(ctx, imports, imported, &candidate) && !wide.contains(&candidate) {
            wide.push(candidate);
        }
    }
    for (_, imported) in &imports.on_demand_static {
        if let Some(found) = member_type(ctx, imported, name).filter(|found| !wide.contains(found)) {
            wide.push(found);
        }
    }
    push(groups, Tag::OnDemand, wide);
}

/// Whether an on-demand import of a package brings in one of its classes: one that is not public stays hidden
/// from a file of another package.
fn importable(ctx: &Ctx, imports: &Imports, package: &str, class: &str) -> bool {
    ctx.machine
        .resolver
        .index
        .get(class)
        .is_none_or(|info| info.package != package || info.flags & flag::PUBLIC != 0 || info.package == imports.package)
}

/// The classes whose body a node sits in, innermost first, as the type model names them, with their declarations.
/// A class's annotations and header are outside its body.
pub fn enclosing_declarations(ctx: &Ctx, at: u32) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    let mut inner = at;
    for holder in ctx.ancestors(at) {
        if TYPE_DECLARATIONS.contains(&ctx.name(holder)) && ctx.name(inner).ends_with("Body") {
            found.extend(ctx.class_name(holder).map(|name| (name, holder)));
        }
        inner = holder;
    }
    found
}

pub fn enclosing_classes(ctx: &Ctx, at: u32) -> Vec<String> {
    enclosing_declarations(ctx, at)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}
