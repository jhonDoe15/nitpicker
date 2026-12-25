//! The rule's options, as typescript-eslint reads them with its defaults, and its messages with the four the preset
//! words in its own way.
use serde::Deserialize;

pub const SETTING: &str = "strict-boolean-expressions.options";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Options {
    pub allow_any: bool,
    pub allow_nullable_boolean: bool,
    pub allow_nullable_enum: bool,
    pub allow_nullable_number: bool,
    pub allow_nullable_object: bool,
    pub allow_nullable_string: bool,
    pub allow_number: bool,
    pub allow_rule_to_run_without_strict_null_checks_i_know_what_i_am_doing: bool,
    pub allow_string: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            allow_any: false,
            allow_nullable_boolean: false,
            allow_nullable_enum: false,
            allow_nullable_number: false,
            allow_nullable_object: true,
            allow_nullable_string: false,
            allow_number: true,
            allow_rule_to_run_without_strict_null_checks_i_know_what_i_am_doing: false,
            allow_string: true,
        }
    }
}

/// The options given for the file, or `None` when they cannot be read, an unknown key included, and the rule must
/// stay with ESLint, whose schema rejects them.
pub fn options_of(setting: Option<&str>) -> Option<Options> {
    match setting {
        None | Some("") => Some(Options::default()),
        Some(json) => serde_json::from_str(json).ok(),
    }
}

/// `isStrictCompilerOptionEnabled(options, 'strictNullChecks')`.
pub fn is_strict_null_checks(compiler_options: &serde_json::Value) -> bool {
    let strict = compiler_options["strict"].as_bool() == Some(true);
    let own = &compiler_options["strictNullChecks"];
    if strict {
        own.as_bool() != Some(false)
    } else {
        own.as_bool() == Some(true)
    }
}

const NUMBER_FORMS: &str = " Compare it instead: `count > 0`, `index !== -1`, `items.length > 0`; for a default write `value ?? fallback`. \
An exception fits only when 0 must take the same path as a missing value.";
const NULLABLE_FORMS: &str = " Test the missing case and the number apart: `value !== undefined`, `value !== undefined && value > 0`, or \
`value ?? fallback` for a default. An exception fits only when 0 must take the same path as a missing value.";
const OTHER_FORMS: &str = " Compare the value instead: `value !== undefined`, `count > 0`, `name !== ''`. An exception fits only when \
every falsy member must take the same path.";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    Any,
    NullableBoolean,
    NullableEnum,
    NullableNumber,
    NullableObject,
    NullableString,
    Nullish,
    Number,
    Object,
    Other,
    String,
}

impl Problem {
    /// `ALWAYS_SETTLED`: the preset drops these, the value's type decides the branch on its own.
    pub fn is_settled(self) -> bool {
        matches!(self, Problem::Object | Problem::Nullish)
    }

    pub fn message(self, context: &str) -> String {
        match self {
            Problem::Any => {
                format!("Unexpected any value in {context}. An explicit comparison or type conversion is required.")
            }
            Problem::NullableBoolean => {
                format!("Unexpected nullable boolean value in {context}. Please handle the nullish case explicitly.")
            }
            Problem::NullableEnum => {
                format!(
                    "Unexpected nullable enum value in {context}. Please handle the nullish/zero/NaN cases explicitly.{NULLABLE_FORMS}"
                )
            }
            Problem::NullableNumber => {
                format!("Unexpected nullable number value in {context}: 0 reads as missing.{NULLABLE_FORMS}")
            }
            Problem::NullableObject => {
                format!("Unexpected nullable object value in {context}. An explicit null check is required.")
            }
            Problem::NullableString => format!(
                "Unexpected nullable string value in {context}. Please handle the nullish/empty cases explicitly."
            ),
            Problem::Nullish => "Unexpected nullish value in conditional. The condition is always false.".to_string(),
            Problem::Number => format!("Unexpected number value in {context}: 0 and NaN read as false.{NUMBER_FORMS}"),
            Problem::Object => format!("Unexpected object value in {context}. The condition is always true."),
            Problem::Other => {
                format!("Unexpected value in conditional. A boolean expression is required.{OTHER_FORMS}")
            }
            Problem::String => {
                format!("Unexpected string value in {context}. An explicit empty string check is required.")
            }
        }
    }
}

pub const NO_STRICT_NULL_CHECK: &str =
    "This rule requires the `strictNullChecks` compiler option to be turned on to function correctly.";
pub const ASYNC_PREDICATE: &str = "Predicate function should not be 'async'; expected a boolean return type.";
