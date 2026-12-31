//! PMD's `CommentRequiredRule`: which declarations must or must not have a documentation comment.
use super::Comments;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_saying;
use crate::java::types::model::Type;

/// Each property, what its message calls the comments, and its default.
const KINDS: &[(&str, &str, &str)] = &[
    (
        "accessorCommentRequirement",
        "Comments on getters and setters\"",
        "Ignored",
    ),
    (
        "methodWithOverrideCommentRequirement",
        "Comments on @Override methods",
        "Ignored",
    ),
    ("classCommentRequirement", "Class comments", "Required"),
    ("fieldCommentRequirement", "Field comments", "Required"),
    (
        "publicMethodCommentRequirement",
        "Public method and constructor comments",
        "Required",
    ),
    (
        "protectedMethodCommentRequirement",
        "Protected method constructor comments",
        "Required",
    ),
    ("enumCommentRequirement", "Enum comments", "Required"),
    (
        "serialVersionUIDCommentRequired",
        "Serial version UID comments",
        "Ignored",
    ),
    (
        "serialPersistentFieldsCommentRequired",
        "Serial persistent fields comments",
        "Ignored",
    ),
];

pub fn comment_required(ctx: &Ctx, out: &mut Vec<Hit>) {
    let comments = Comments::of(ctx.file);
    let declarations = ctx.all_of(&[
        "ClassDeclaration",
        "EnumDeclaration",
        "FieldDeclaration",
        "MethodDeclaration",
        "ConstructorDeclaration",
    ]);
    for declaration in declarations {
        let Some((property, comment, default)) = kind_of(ctx, declaration) else {
            continue;
        };
        let is_documented = comments.documentation(ctx, declaration).is_some();
        let requirement = ctx.property(property).unwrap_or(default);
        let is_wrong = match requirement {
            "Required" => !is_documented,
            "Unwanted" => is_documented,
            _ => false,
        };
        if is_wrong {
            let message = format!("{comment} are {}", requirement.to_lowercase());
            out.push(hit_saying(declaration, message));
        }
    }
}

fn kind_of(ctx: &Ctx, declaration: u32) -> Option<&'static (&'static str, &'static str, &'static str)> {
    let property = match ctx.name(declaration) {
        "ClassDeclaration" => "classCommentRequirement",
        "EnumDeclaration" => "enumCommentRequirement",
        "FieldDeclaration" => field_property(ctx, declaration),
        "MethodDeclaration" if ctx.flag(declaration, "Overridden") => "methodWithOverrideCommentRequirement",
        "MethodDeclaration" if ctx.is_getter_or_setter(declaration) => "accessorCommentRequirement",
        _ => match ctx.text(declaration, "Visibility").as_str() {
            "public" => "publicMethodCommentRequirement",
            "protected" => "protectedMethodCommentRequirement",
            _ => return None,
        },
    };
    KINDS.iter().find(|(name, ..)| *name == property)
}

fn field_property(ctx: &Ctx, field: u32) -> &'static str {
    let has = |modifier: &str| ctx.has_modifier(field, modifier);
    let holds = |name: &str, of_type: &dyn Fn(u32) -> bool| {
        ctx.declared_variables(field)
            .any(|variable| ctx.text(variable, "Name") == name && of_type(variable))
    };
    let is_long = |variable| matches!(ctx.type_of(variable), Some(Type::Primitive("long")));
    let is_field_list = |variable| ctx.type_is(variable, "java.io.ObjectStreamField[]");
    if !has("static") || !has("final") {
        "fieldCommentRequirement"
    } else if holds("serialVersionUID", &is_long) {
        "serialVersionUIDCommentRequired"
    } else if has("private") && holds("serialPersistentFields", &is_field_list) {
        "serialPersistentFieldsCommentRequired"
    } else {
        "fieldCommentRequirement"
    }
}
