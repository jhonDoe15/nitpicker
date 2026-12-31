//! PMD's `CommentDefaultAccessModifierRule`: package-private declarations without a comment that says so.
use super::{Comment, Comments};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::message::signature;
use crate::java::pmd::coded::naming::whole;

const COMMENT: &str = "\\/\\*\\s*(default|package)\\s*\\*\\/";
const IGNORED: &[&str] = &[
    "com.google.common.annotations.VisibleForTesting",
    "android.support.annotation.VisibleForTesting",
    "co.elastic.clients.util.VisibleForTesting",
    "org.junit.jupiter.api.AfterAll",
    "org.junit.jupiter.api.AfterEach",
    "org.junit.jupiter.api.BeforeAll",
    "org.junit.jupiter.api.BeforeEach",
    "org.junit.jupiter.api.RepeatedTest",
    "org.junit.jupiter.api.Test",
    "org.junit.jupiter.api.TestFactory",
    "org.junit.jupiter.api.TestTemplate",
    "org.junit.jupiter.api.extension.RegisterExtension",
    "org.junit.jupiter.params.ParameterizedTest",
    "org.testng.annotations.Test",
    "org.testng.annotations.AfterClass",
    "org.testng.annotations.AfterGroups",
    "org.testng.annotations.AfterMethod",
    "org.testng.annotations.AfterSuite",
    "org.testng.annotations.AfterTest",
    "org.testng.annotations.BeforeClass",
    "org.testng.annotations.BeforeGroups",
    "org.testng.annotations.BeforeMethod",
    "org.testng.annotations.BeforeSuite",
    "org.testng.annotations.BeforeTest",
];

pub fn comment_default_access_modifier(ctx: &Ctx, out: &mut Vec<Hit>) {
    let declarations = ctx.all_of(&[
        "MethodDeclaration",
        "ConstructorDeclaration",
        "FieldDeclaration",
        "ClassDeclaration",
        "EnumDeclaration",
        "RecordDeclaration",
        "AnnotationTypeDeclaration",
    ]);
    let ignored = ctx.property_list("ignoredAnnotations", IGNORED);
    let pattern = whole(ctx.property("regex").unwrap_or(COMMENT));
    let comments = Comments::of(ctx.file);
    for declaration in declarations {
        if ctx.text(declaration, "Visibility") != "package" || is_left_out(ctx, declaration) {
            continue;
        }
        let says_so = |comment: &Comment| {
            let pattern = pattern.as_ref();
            pattern.is_some_and(|pattern| pattern.is_match(&comment.text).unwrap_or(false))
        };
        if !near(ctx, &comments, declaration).into_iter().any(says_so)
            && !ignored.iter().any(|name| ctx.annotation_present(declaration, name))
        {
            let (kind, name) = shown(ctx, declaration);
            out.push(hit_with(declaration, &[&kind, &name]));
        }
    }
}

fn is_type(ctx: &Ctx, declaration: u32) -> bool {
    !matches!(
        ctx.name(declaration),
        "MethodDeclaration" | "ConstructorDeclaration" | "FieldDeclaration"
    )
}

/// A top-level type the ruleset does not ask for, and a field that `@Value` makes private.
fn is_left_out(ctx: &Ctx, declaration: u32) -> bool {
    if is_type(ctx, declaration) {
        return !ctx.flag(declaration, "Nested")
            && (ctx.flag(declaration, "RegularInterface") || !ctx.property_flag("checkTopLevelTypes", false));
    }
    ctx.is(declaration, "FieldDeclaration")
        && ctx
            .enclosing_type(declaration)
            .is_some_and(|owner| ctx.annotation_present(owner, "lombok.Value"))
}

/// PMD's `getLeadingComments`: the comments before and inside the modifiers, then before and inside what follows
/// written ones; for a constructor those of all of it.
fn near<'c>(ctx: &Ctx, comments: &'c Comments, declaration: u32) -> Vec<&'c Comment> {
    let inside = |node: u32| comments.around(ctx, node).iter();
    if ctx.is(declaration, "ConstructorDeclaration") {
        return inside(declaration).collect();
    }
    let Some(modifiers) = ctx.kid(declaration, "ModifierList") else {
        return Vec::new();
    };
    let is_written = !ctx.source_text(modifiers).is_empty();
    let next = ctx.nth(declaration, 1).filter(|_| is_written);
    inside(modifiers).chain(next.into_iter().flat_map(inside)).collect()
}

fn shown(ctx: &Ctx, declaration: u32) -> (String, String) {
    let kind = match ctx.name(declaration) {
        "MethodDeclaration" => return ("method".to_string(), signature(ctx, declaration)),
        "ConstructorDeclaration" => return ("constructor".to_string(), signature(ctx, declaration)),
        "FieldDeclaration" => {
            let first = ctx.declared_variables(declaration).next();
            return (
                "field".to_string(),
                first.map_or_default(|first| ctx.text(first, "Name")),
            );
        }
        "EnumDeclaration" => "enum",
        "RecordDeclaration" => "record",
        "AnnotationTypeDeclaration" => "annotation",
        _ => "class",
    };
    let place = if ctx.flag(declaration, "Nested") {
        "nested"
    } else {
        "top-level"
    };
    (format!("{place} {kind}"), ctx.text(declaration, "SimpleName"))
}
