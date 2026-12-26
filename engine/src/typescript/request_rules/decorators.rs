//! What a decorator says about a field: a rule, a neutral remark, or something that may check the value another way.
use super::facts::Decorator;

const VALIDATOR: &str = "class-validator";
const TRANSFORMER: &str = "class-transformer";
/// Rules that a field holding an object, or a list of them, can carry beside the nested check.
const AROUND: [&str; 11] = [
    "IsOptional",
    "IsDefined",
    "IsNotEmpty",
    "IsNotEmptyObject",
    "IsObject",
    "IsArray",
    "ArrayNotEmpty",
    "ArrayMinSize",
    "ArrayMaxSize",
    "ArrayUnique",
    "ValidateIf",
];
/// Marks that check nothing about the value.
const NO_RULE: [&str; 4] = ["IsOptional", "Allow", "ValidateIf", "ValidateNested"];
/// Rules that a GraphQL schema enforces already through the type of the field.
const IN_SCHEMA: [&str; 7] = [
    "IsString",
    "IsInt",
    "IsNumber",
    "IsBoolean",
    "IsArray",
    "IsEnum",
    "IsDefined",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Nested,
    Typed,
    /// A rule about the object or the list itself.
    Around,
    /// `@Expose`, which keeps the field where only named ones are kept.
    Exposed,
    /// Documentation or schema remarks.
    Neutral,
    /// Anything else: it may check or replace the value.
    Other,
}

pub fn role(decorator: &Decorator) -> Role {
    let name = decorator.name.as_str();
    match decorator.source.as_deref() {
        Some(VALIDATOR) if name == "ValidateNested" => Role::Nested,
        Some(VALIDATOR) if AROUND.contains(&name) => Role::Around,
        Some(TRANSFORMER) if name == "Type" => Role::Typed,
        Some(TRANSFORMER) if name == "Expose" => Role::Exposed,
        Some("@nestjs/swagger") => Role::Neutral,
        Some("@nestjs/graphql") if name == "Field" => Role::Neutral,
        _ => Role::Other,
    }
}

pub fn is_rule(decorator: &Decorator) -> bool {
    decorator.source.as_deref() == Some(VALIDATOR) && !NO_RULE.contains(&decorator.name.as_str())
}

pub fn repeats_schema(decorator: &Decorator) -> bool {
    IN_SCHEMA.contains(&decorator.name.as_str())
}

pub fn is_optional(decorator: &Decorator) -> bool {
    decorator.source.as_deref() == Some(VALIDATOR) && decorator.name == "IsOptional"
}

/// The class is stored: its objects are picked by key, not sent in full.
pub fn stores(decorator: &Decorator) -> bool {
    matches!(
        decorator.name.as_str(),
        "Entity" | "Schema" | "Table" | "Model" | "ObjectType" | "Embeddable" | "modelOptions"
    )
}
