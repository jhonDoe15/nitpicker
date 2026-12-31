//! Rules about constructors, classes without one and classes that only hold static members.
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::{hit, hit_saying};

const INJECTION: &[&str] = &[
    "javax.inject.Inject",
    "com.google.inject.Inject",
    "org.springframework.beans.factory.annotation.Autowired",
];
const LOMBOK_CONSTRUCTORS: &[&str] = &[
    "lombok.NoArgsConstructor",
    "lombok.RequiredArgsConstructor",
    "lombok.AllArgsConstructor",
];

fn visibility(ctx: &Ctx, owner: u32) -> String {
    ctx.text(owner, "Visibility")
}

fn constructors(ctx: &Ctx, declaration: u32) -> Vec<u32> {
    ctx.declarations(declaration, "ConstructorDeclaration")
}

/// A body that is empty or holds only `super()`.
fn empty_body(ctx: &Ctx, constructor: u32) -> bool {
    let Some(body) = ctx.kid(constructor, "Block") else {
        return false;
    };
    match ctx.kids(body) {
        [] => true,
        [only] => {
            ctx.is(*only, "ExplicitConstructorInvocation")
                && ctx.flag(*only, "Super")
                && ctx.whole(*only, "ArgumentCount") == Some(0)
        }
        _ => false,
    }
}

pub fn unnecessary_constructor(ctx: &Ctx, out: &mut Vec<Hit>) {
    let ignored = ctx.property_list("ignoredAnnotations", INJECTION);
    let mut declarations: Vec<u32> = ctx
        .all("ClassDeclaration")
        .iter()
        .copied()
        .filter(|class| ctx.flag(*class, "RegularClass"))
        .chain(ctx.all("EnumDeclaration").iter().copied())
        .collect();
    declarations.sort_unstable();
    for declaration in declarations {
        let found = constructors(ctx, declaration);
        let [constructor] = found.as_slice() else { continue };
        let visible = if ctx.is(declaration, "EnumDeclaration") {
            visibility(ctx, *constructor) == "private"
        } else {
            visibility(ctx, declaration) == visibility(ctx, *constructor)
        };
        let annotated = ignored.iter().any(|name| ctx.annotation_present(*constructor, name));
        if ctx.whole(*constructor, "Arity") == Some(0)
            && !annotated
            && visible
            && empty_body(ctx, *constructor)
            && ctx.kid(*constructor, "ThrowsList").is_none()
        {
            out.push(hit(*constructor));
        }
    }
}

/// The value of an annotation member, as the names it refers to.
fn member_names(ctx: &Ctx, annotation: u32, member: &str) -> Option<Vec<String>> {
    let list = ctx.kid(annotation, "AnnotationMemberList")?;
    let pair = ctx
        .kids_named(list, "MemberValuePair")
        .find(|pair| ctx.text(*pair, "Name") == member)?;
    let value = ctx.nth(pair, 0)?;
    let values: Vec<u32> = if ctx.is(value, "MemberValueArrayInitializer") {
        ctx.kids(value).to_vec()
    } else {
        vec![value]
    };
    Some(
        values
            .into_iter()
            .filter(|value| matches!(ctx.name(*value), "VariableAccess" | "FieldAccess"))
            .map(|value| ctx.text(value, "Name"))
            .collect(),
    )
}

fn public_lombok_constructors(ctx: &Ctx, class: u32) -> bool {
    ctx.annotations(class).into_iter().any(|annotation| {
        LOMBOK_CONSTRUCTORS.iter().any(|name| ctx.type_is(annotation, name))
            && !member_names(ctx, annotation, "access")
                .unwrap_or_default()
                .iter()
                .any(|name| name == "PRIVATE")
    })
}

fn has_subclasses(ctx: &Ctx, class: u32) -> bool {
    let Some(name) = ctx.class_name(class) else {
        return false;
    };
    TYPE_DECLARATIONS
        .iter()
        .flat_map(|kind| ctx.all(kind).iter().copied())
        .any(|other| other != class && extends(ctx, other, &name))
}

/// Whether a type declaration is a subtype of the named class; an anonymous class by the type it is created from.
/// PMD tests against the erased class here, so a raw `extends` counts as well.
fn extends(ctx: &Ctx, other: u32, name: &str) -> bool {
    let typed = if ctx.is(other, "AnonymousClassDeclaration") {
        ctx.parent(other).and_then(|call| ctx.kid(call, "ClassType"))
    } else {
        Some(other)
    };
    let index = ctx.machine.resolver.index;
    typed
        .and_then(|typed| ctx.type_of(typed))
        .is_some_and(|kind| index.is_subtype(&kind.erased().name(), &name.replace('$', ".")))
}

pub fn only_private_constructors_should_be_final(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &class in ctx.all("ClassDeclaration") {
        if !ctx.flag(class, "RegularClass")
            || ctx.has_modifier(class, "final")
            || ctx.annotation_present(class, "lombok.Value")
            || public_lombok_constructors(ctx, class)
        {
            continue;
        }
        let found = constructors(ctx, class);
        let only_private = found
            .iter()
            .all(|constructor| visibility(ctx, *constructor) == "private")
            && (visibility(ctx, class) == "private" || !found.is_empty());
        if only_private && !has_subclasses(ctx, class) {
            out.push(hit(class));
        }
    }
}

const IGNORED_CLASS_ANNOTATIONS: &[&str] = &["lombok.experimental.UtilityClass", "org.junit.runner.RunWith"];

fn lombok_private_constructor(ctx: &Ctx, class: u32) -> bool {
    ctx.annotations(class).into_iter().any(|annotation| {
        ctx.type_is(annotation, "lombok.NoArgsConstructor")
            && member_names(ctx, annotation, "access").is_some_and(|names| names.iter().any(|name| name == "PRIVATE"))
    })
}

pub fn use_utility_class(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &class in ctx.all("ClassDeclaration") {
        if IGNORED_CLASS_ANNOTATIONS
            .iter()
            .any(|name| ctx.annotation_present(class, name))
            || ctx.type_is(class, "junit.framework.TestSuite")
            || ctx.flag(class, "Interface")
            || ctx.flag(class, "Abstract")
            || crate::java::pmd::coded::naming::has_supertypes(ctx, class)
        {
            continue;
        }
        let Some(body) = ctx.kid(class, "ClassBody") else {
            continue;
        };
        let (mut methods, mut open_constructor, mut constructor) = (false, false, false);
        let mut instance = false;
        for &member in ctx.kids(body) {
            match ctx.name(member) {
                "FieldDeclaration" if !ctx.has_modifier(member, "static") => instance = true,
                "ConstructorDeclaration" => {
                    constructor = true;
                    open_constructor |= visibility(ctx, member) != "private";
                }
                "MethodDeclaration" => {
                    methods |= visibility(ctx, member) != "private";
                    instance |= !ctx.has_modifier(member, "static");
                }
                _ => {}
            }
            if instance {
                break;
            }
        }
        if instance {
            continue;
        }
        open_constructor |=
            !constructor && visibility(ctx, class) != "private" && !lombok_private_constructor(ctx, class);
        if methods && open_constructor {
            out.push(hit_saying(
                class,
                "This utility class has a non-private constructor".to_string(),
            ));
        }
    }
}

const LOMBOK: &[&str] = &[
    "lombok.Data",
    "lombok.Value",
    "lombok.Builder",
    "lombok.NoArgsConstructor",
    "lombok.RequiredArgsConstructor",
    "lombok.AllArgsConstructor",
];

pub fn at_least_one_constructor(ctx: &Ctx, out: &mut Vec<Hit>) {
    let ignored = ctx.property_list("ignoredAnnotations", LOMBOK);
    for &class in ctx.all("ClassDeclaration") {
        if !ctx.flag(class, "RegularClass")
            || ctx.has_modifier(class, "static")
            || !constructors(ctx, class).is_empty()
            || ignored.iter().any(|name| ctx.annotation_present(class, name))
        {
            continue;
        }
        let mut members = ctx.declarations(class, "FieldDeclaration");
        members.extend(ctx.declarations(class, "MethodDeclaration"));
        if members.is_empty() || members.iter().any(|member| !ctx.has_modifier(*member, "static")) {
            out.push(hit(class));
        }
    }
}
