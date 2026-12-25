//! `inspectVariantTypes` and `determineReportType`: what kinds of value a condition's type holds, and which of
//! them the options let through.
use super::options::Options;
use super::options::Problem;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags as flags;

pub const NULLISH: u16 = 1;
pub const BOOLEAN: u16 = 1 << 1;
pub const TRUTHY_BOOLEAN: u16 = 1 << 2;
pub const STRING: u16 = 1 << 3;
pub const TRUTHY_STRING: u16 = 1 << 4;
pub const NUMBER: u16 = 1 << 5;
pub const TRUTHY_NUMBER: u16 = 1 << 6;
pub const ENUM: u16 = 1 << 7;
pub const OBJECT: u16 = 1 << 8;
pub const ANY: u16 = 1 << 9;
pub const NEVER: u16 = 1 << 10;

const NULLISH_FLAGS: u32 = flags::NULL | flags::UNDEFINED | flags::VOID_LIKE;
const NUMBER_FLAGS: u32 = flags::NUMBER_LIKE | flags::BIG_INT_LIKE;
const ANY_FLAGS: u32 = flags::TYPE_PARAMETER | flags::ANY | flags::UNKNOWN;
const KNOWN_FLAGS: u32 = NULLISH_FLAGS
    | flags::BOOLEAN_LIKE
    | flags::STRING_LIKE
    | NUMBER_FLAGS
    | flags::TYPE_PARAMETER
    | flags::ANY
    | flags::UNKNOWN
    | flags::NEVER;

fn has(part: &Type, wanted: u32) -> bool {
    part.flags & wanted != 0
}

/// `unionConstituents`: the members of a union, or the type itself.
pub fn constituents(types: &mut Types, kind: &Type) -> Vec<Type> {
    if has(kind, flags::UNION) {
        types.parts(kind).to_vec()
    } else {
        vec![kind.clone()]
    }
}

/// `intersectionConstituents`: the members of an intersection, or the type itself.
pub fn intersection_constituents(types: &mut Types, kind: &Type) -> Vec<Type> {
    if has(kind, flags::INTERSECTION) {
        types.parts(kind).to_vec()
    } else {
        vec![kind.clone()]
    }
}

fn is_true_literal(part: &Type) -> bool {
    has(part, flags::BOOLEAN_LITERAL)
        && (part.intrinsic_name.as_deref() == Some("true")
            || part.value.as_ref().and_then(serde_json::Value::as_bool) == Some(true))
}

fn is_truthy_string(part: &Type) -> bool {
    has(part, flags::STRING_LITERAL)
        && part
            .value
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .is_some_and(|text| !text.is_empty())
}

fn is_truthy_number(part: &Type) -> bool {
    has(part, flags::NUMBER_LITERAL)
        && part
            .value
            .as_ref()
            .and_then(serde_json::Value::as_f64)
            .is_some_and(|number| number != 0.0)
}

/// `isBrandedBoolean`: an intersection with `boolean` or a boolean literal among its members.
fn is_branded_boolean(types: &mut Types, part: &Type) -> bool {
    has(part, flags::INTERSECTION)
        && types
            .parts(part)
            .iter()
            .any(|member| has(member, flags::BOOLEAN | flags::BOOLEAN_LITERAL))
}

pub fn variants(types: &mut Types, parts: &[Type]) -> u16 {
    let mut found = 0;
    if parts.iter().any(|part| has(part, NULLISH_FLAGS)) {
        found |= NULLISH;
    }
    let booleans: Vec<&Type> = parts.iter().filter(|part| has(part, flags::BOOLEAN_LIKE)).collect();
    match booleans.as_slice() {
        [single] => {
            found |= if is_true_literal(single) {
                TRUTHY_BOOLEAN
            } else {
                BOOLEAN
            }
        }
        [_, _] => found |= BOOLEAN,
        _ => {}
    }
    let strings: Vec<&Type> = parts.iter().filter(|part| has(part, flags::STRING_LIKE)).collect();
    if !strings.is_empty() {
        found |= if strings.iter().all(|part| is_truthy_string(part)) {
            TRUTHY_STRING
        } else {
            STRING
        };
    }
    let numbers: Vec<&Type> = parts.iter().filter(|part| has(part, NUMBER_FLAGS)).collect();
    if !numbers.is_empty() {
        found |= if numbers.iter().all(|part| is_truthy_number(part)) {
            TRUTHY_NUMBER
        } else {
            NUMBER
        };
    }
    if parts.iter().any(|part| has(part, flags::ENUM_LIKE)) {
        found |= ENUM;
    }
    let others: Vec<&Type> = parts.iter().filter(|part| !has(part, KNOWN_FLAGS)).collect();
    if !others.is_empty() {
        let branded = parts.iter().any(|part| is_branded_boolean(types, part));
        found |= if branded { BOOLEAN } else { OBJECT };
    }
    if parts.iter().any(|part| has(part, ANY_FLAGS)) {
        found |= ANY;
    }
    if parts.iter().any(|part| has(part, flags::NEVER)) {
        found |= NEVER;
    }
    found
}

const NULLABLE_ENUMS: [u16; 8] = [
    NULLISH | NUMBER | ENUM,
    NULLISH | STRING | ENUM,
    NULLISH | TRUTHY_NUMBER | ENUM,
    NULLISH | TRUTHY_STRING | ENUM,
    NULLISH | TRUTHY_NUMBER | TRUTHY_STRING | ENUM,
    NULLISH | TRUTHY_NUMBER | STRING | ENUM,
    NULLISH | TRUTHY_STRING | NUMBER | ENUM,
    NULLISH | NUMBER | STRING | ENUM,
];

fn unless(allowed: bool, problem: Problem) -> Option<Problem> {
    (!allowed).then_some(problem)
}

/// `determineReportType`.
pub fn report_type(found: u16, options: &Options) -> Option<Problem> {
    let is = |wanted: u16| found == wanted;
    if is(BOOLEAN) || is(TRUTHY_BOOLEAN) || is(NEVER) {
        return None;
    }
    if is(NULLISH) {
        return Some(Problem::Nullish);
    }
    if is(NULLISH | TRUTHY_BOOLEAN) {
        return None;
    }
    if is(NULLISH | BOOLEAN) {
        return unless(options.allow_nullable_boolean, Problem::NullableBoolean);
    }
    if (options.allow_number && is(NULLISH | TRUTHY_NUMBER)) || (options.allow_string && is(NULLISH | TRUTHY_STRING)) {
        return None;
    }
    if is(STRING) || is(TRUTHY_STRING) {
        return unless(options.allow_string, Problem::String);
    }
    if is(NULLISH | STRING) {
        return unless(options.allow_nullable_string, Problem::NullableString);
    }
    if is(NUMBER) || is(TRUTHY_NUMBER) {
        return unless(options.allow_number, Problem::Number);
    }
    if is(NULLISH | NUMBER) {
        return unless(options.allow_nullable_number, Problem::NullableNumber);
    }
    if is(OBJECT) {
        return Some(Problem::Object);
    }
    if is(NULLISH | OBJECT) {
        return unless(options.allow_nullable_object, Problem::NullableObject);
    }
    if NULLABLE_ENUMS.contains(&found) {
        return unless(options.allow_nullable_enum, Problem::NullableEnum);
    }
    if is(ANY) {
        return unless(options.allow_any, Problem::Any);
    }
    Some(Problem::Other)
}
