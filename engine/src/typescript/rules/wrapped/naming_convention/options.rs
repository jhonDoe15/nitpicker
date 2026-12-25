//! The rule's options as typescript-eslint normalizes them: one config per selector, each selector's configs in the
//! order it tries them.
use crate::typescript::js_regex::JsRegex;
use serde_json::Value;

pub const SELECTORS: [&str; 19] = [
    "variable",
    "function",
    "parameter",
    "parameterProperty",
    "classicAccessor",
    "enumMember",
    "classMethod",
    "objectLiteralMethod",
    "typeMethod",
    "classProperty",
    "objectLiteralProperty",
    "typeProperty",
    "autoAccessor",
    "class",
    "interface",
    "typeAlias",
    "enum",
    "typeParameter",
    "import",
];
const META: [(&str, i64); 7] = [
    ("default", -1),
    ("variableLike", 7),
    ("memberLike", 8184),
    ("typeLike", 253_952),
    ("method", 448),
    ("property", 3584),
    ("accessor", 4112),
];
pub const FORMATS: [&str; 6] = [
    "camelCase",
    "strictCamelCase",
    "PascalCase",
    "StrictPascalCase",
    "snake_case",
    "UPPER_CASE",
];
const UNDERSCORES: [&str; 6] = [
    "forbid",
    "allow",
    "require",
    "requireDouble",
    "allowDouble",
    "allowSingleOrDouble",
];
const MODIFIERS: [&str; 17] = [
    "const",
    "readonly",
    "static",
    "public",
    "protected",
    "private",
    "#private",
    "abstract",
    "destructured",
    "global",
    "exported",
    "unused",
    "requiresQuotes",
    "override",
    "async",
    "default",
    "namespace",
];

pub fn modifier(name: &str) -> u32 {
    MODIFIERS
        .iter()
        .position(|known| *known == name)
        .map_or(0, |at| 1 << at)
}

pub fn selector_bit(name: &str) -> i64 {
    SELECTORS
        .iter()
        .position(|known| *known == name)
        .map_or(0, |at| 1 << at)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Underscore {
    Forbid,
    Allow,
    Require,
    RequireDouble,
    AllowDouble,
    AllowSingleOrDouble,
}

pub struct Pattern {
    pub regex: Option<JsRegex>,
    pub source: String,
    pub matches: Option<bool>,
}

impl Pattern {
    pub fn test(&self, units: &[u16]) -> bool {
        self.regex.as_ref().and_then(|regex| regex.test(units)) == Some(true)
    }
}

pub struct Config {
    pub selector: i64,
    pub custom: Option<Pattern>,
    pub filter: Option<Pattern>,
    /// Indexes into `FORMATS`.
    pub format: Option<Vec<usize>>,
    pub leading: Option<Underscore>,
    pub trailing: Option<Underscore>,
    pub modifiers: Option<Vec<u32>>,
    pub prefix: Option<Vec<String>>,
    pub suffix: Option<Vec<String>>,
    pub weight: i64,
}

fn pattern(regex: &str, matches: Option<bool>) -> Pattern {
    Pattern {
        regex: JsRegex::new(regex, "u"),
        source: regex.to_string(),
        matches,
    }
}

fn underscore(value: Option<&Value>) -> Option<Underscore> {
    let at = UNDERSCORES
        .iter()
        .position(|known| Some(*known) == value.and_then(Value::as_str))?;
    Some(
        [
            Underscore::Forbid,
            Underscore::Allow,
            Underscore::Require,
            Underscore::RequireDouble,
            Underscore::AllowDouble,
            Underscore::AllowSingleOrDouble,
        ][at],
    )
}

fn strings(value: Option<&Value>) -> Option<Vec<String>> {
    let items: Vec<String> = value?
        .as_array()?
        .iter()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect();
    (!items.is_empty()).then_some(items)
}

fn selector_value(name: &str) -> i64 {
    META.iter()
        .find(|(meta, _)| *meta == name)
        .map_or_else(|| selector_bit(name), |(_, value)| *value)
}

pub fn is_meta(selector: i64) -> bool {
    META.iter().any(|(_, value)| *value == selector)
}

fn configs_of(option: &Value) -> Vec<Config> {
    let modifiers: Option<Vec<u32>> = option
        .get("modifiers")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(modifier).collect());
    let mut weight = modifiers
        .iter()
        .flatten()
        .fold(0i64, |weight, bit| weight | i64::from(*bit));
    if option.get("filter").is_some_and(|filter| !filter.is_null()) {
        weight |= 1 << 30;
    }
    let selectors: Vec<&str> = match option.get("selector") {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
        Some(Value::String(name)) => vec![name.as_str()],
        _ => Vec::new(),
    };
    selectors
        .into_iter()
        .map(|selector| Config {
            selector: selector_value(selector),
            custom: option.get("custom").filter(|custom| custom.is_object()).map(|custom| {
                pattern(
                    custom.get("regex").and_then(Value::as_str).unwrap_or_default(),
                    custom.get("match").and_then(Value::as_bool),
                )
            }),
            filter: match option.get("filter") {
                Some(Value::String(regex)) => Some(pattern(regex, Some(true))),
                Some(filter @ Value::Object(_)) => Some(pattern(
                    filter.get("regex").and_then(Value::as_str).unwrap_or_default(),
                    filter.get("match").and_then(Value::as_bool),
                )),
                _ => None,
            },
            format: option.get("format").and_then(Value::as_array).map(|items| {
                items
                    .iter()
                    .filter_map(|item| FORMATS.iter().position(|known| Some(*known) == item.as_str()))
                    .collect()
            }),
            leading: underscore(option.get("leadingUnderscore")),
            trailing: underscore(option.get("trailingUnderscore")),
            modifiers: modifiers.clone(),
            prefix: strings(option.get("prefix")),
            suffix: strings(option.get("suffix")),
            weight,
        })
        .collect()
}

const DEFAULTS: &str = r#"[{"format":["camelCase"],"leadingUnderscore":"allow","selector":"default","trailingUnderscore":"allow"},{"format":["camelCase","PascalCase"],"selector":"import"},{"format":["camelCase","UPPER_CASE"],"leadingUnderscore":"allow","selector":"variable","trailingUnderscore":"allow"},{"format":["PascalCase"],"selector":"typeLike"}]"#;

/// Every config the options give, the defaults when there are none.
pub fn configs(text: Option<&str>) -> Vec<Config> {
    let given: Vec<Value> = text
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let options: Vec<Value> = if given.is_empty() {
        serde_json::from_str(DEFAULTS).unwrap_or_default()
    } else {
        given
    };
    options.iter().flat_map(configs_of).collect()
}

/// The configs that apply to one selector, in the order its validator tries them.
pub fn for_selector(all: &[Config], selector: i64) -> Vec<&Config> {
    let mut chosen: Vec<&Config> = all
        .iter()
        .filter(|config| config.selector & selector != 0 || config.selector == -1)
        .collect();
    chosen.sort_by_key(|config| {
        let method_or_property = config.selector == 448 || config.selector == 3584;
        (
            is_meta(config.selector),
            !method_or_property,
            -config.selector,
            -config.weight,
        )
    });
    chosen
}
