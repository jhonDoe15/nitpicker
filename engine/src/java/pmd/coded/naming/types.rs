//! Naming conventions for type declarations.
use super::{Convention, PASCAL_CASE};
use crate::java::pmd::coded::ctx::{Ctx, Hit};

const TEST_CLASS: &str = "^Test.*$|^[A-Z][a-zA-Z0-9]*Test(s|Case)?$";

/// PMD `JavaRuleUtil.isUtilityClass`: a regular class with no supertypes whose members are all static, where the
/// last field or method decides whether any of them is visible (PMD overwrites the flag on every member).
pub fn is_utility_class(ctx: &Ctx, declaration: u32) -> bool {
    if !ctx.is(declaration, "ClassDeclaration")
        || !ctx.flag(declaration, "RegularClass")
        || has_supertypes(ctx, declaration)
    {
        return false;
    }
    let Some(body) = ctx.kid(declaration, "ClassBody") else {
        return false;
    };
    let mut any = false;
    for &member in ctx.kids(body) {
        match ctx.name(member) {
            "FieldDeclaration" | "MethodDeclaration" => {
                any = ctx.text(member, "Visibility") != "private" && !ctx.flag(member, "MainMethod");
                if !ctx.has_modifier(member, "static") {
                    return false;
                }
            }
            "Initializer" if !ctx.flag(member, "Static") => return false,
            _ => {}
        }
    }
    any
}

pub fn has_supertypes(ctx: &Ctx, declaration: u32) -> bool {
    ctx.kid(declaration, "ExtendsList").is_some() || ctx.kid(declaration, "ImplementsList").is_some()
}

/// PMD `PrettyPrintingUtil.getPrintableNodeKind` for a type declaration.
pub fn printable_kind(ctx: &Ctx, declaration: u32) -> &'static str {
    match ctx.name(declaration) {
        "ClassDeclaration" if ctx.flag(declaration, "Interface") => "interface",
        "AnnotationTypeDeclaration" => "annotation",
        "EnumDeclaration" => "enum",
        "RecordDeclaration" => "record",
        _ => "class",
    }
}

fn is_test_class(ctx: &Ctx, declaration: u32) -> bool {
    ctx.flag(declaration, "RegularClass")
        && !ctx.flag(declaration, "Abstract")
        && !ctx.flag(declaration, "Nested")
        && (ctx.is_junit3_class(declaration)
            || ctx
                .declarations(declaration, "MethodDeclaration")
                .into_iter()
                .any(|method| ctx.is_test_method(method)))
}

pub fn class_naming_conventions(ctx: &Ctx, out: &mut Vec<Hit>) {
    let mut declarations: Vec<u32> = [
        "ClassDeclaration",
        "EnumDeclaration",
        "AnnotationTypeDeclaration",
        "RecordDeclaration",
    ]
    .iter()
    .flat_map(|name| ctx.all(name).iter().copied())
    .collect();
    declarations.sort_unstable();
    for declaration in declarations {
        let utility = is_utility_class(ctx, declaration);
        let kind = if utility {
            "utility class"
        } else {
            printable_kind(ctx, declaration)
        };
        let (property, default) = match ctx.name(declaration) {
            "EnumDeclaration" => ("enumPattern", PASCAL_CASE),
            "RecordDeclaration" => ("classPattern", PASCAL_CASE),
            "AnnotationTypeDeclaration" => ("annotationPattern", PASCAL_CASE),
            _ if is_test_class(ctx, declaration) => ("testClassPattern", TEST_CLASS),
            _ if utility => ("utilityClassPattern", PASCAL_CASE),
            _ if ctx.flag(declaration, "Interface") => ("interfacePattern", PASCAL_CASE),
            _ if ctx.flag(declaration, "Abstract") => ("abstractClassPattern", PASCAL_CASE),
            _ => ("classPattern", PASCAL_CASE),
        };
        let name = ctx.text(declaration, "SimpleName");
        let convention = Convention {
            property,
            default,
            kind,
        };
        out.extend(convention.check(ctx, declaration, &name));
    }
}
