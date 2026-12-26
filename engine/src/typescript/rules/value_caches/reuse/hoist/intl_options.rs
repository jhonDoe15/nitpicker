//! What the `Intl` constructors take as options without throwing, as ECMA-402 lists it. An option a constructor does
//! not know is ignored, as the constructor ignores it.
use super::literals::{Field, Literal};
use super::locales::is_time_zone;
use regex::Regex;
use std::sync::LazyLock;

const NARROW_TO_LONG: &[&str] = &["narrow", "short", "long"];
const NUMERIC: &[&str] = &["2-digit", "numeric"];
const DATE_STYLES: &[&str] = &["full", "long", "medium", "short"];
const UNITS: &str = "acre bit byte celsius centimeter day degree fahrenheit fluid-ounce foot gallon gigabit gigabyte \
gram hectare hour inch kilobit kilobyte kilogram kilometer liter megabit megabyte meter microsecond mile \
mile-scandinavian milliliter millimeter millisecond minute month nanosecond ounce percent petabyte pound second stone \
terabit terabyte week yard year";
const DATE_PARTS: &[&str] = &[
    "weekday",
    "era",
    "year",
    "month",
    "day",
    "dayPeriod",
    "hour",
    "minute",
    "second",
    "fractionalSecondDigits",
    "timeZoneName",
];
const GROUPINGS: &[&str] = &["", "always", "auto", "false", "min2", "true"];
const DIGIT_RANGES: &[(&str, &str)] = &[
    ("minimumFractionDigits", "maximumFractionDigits"),
    ("minimumSignificantDigits", "maximumSignificantDigits"),
];

static KEYWORD_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Za-z0-9]{3,8}(?:-[A-Za-z0-9]{3,8})*$").expect("pattern"));
static CURRENCY: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Za-z]{3}$").expect("pattern"));

/// What an option may be.
enum Accepts {
    Anything,
    OneOf(&'static [&'static str]),
    Whole(f64, f64),
    Grouping,
    KeywordType,
    Currency,
    Unit,
    TimeZone,
}

fn is_unit(name: &str) -> bool {
    let simple = |unit: &str| UNITS.split(' ').any(|known| known == unit);
    simple(name)
        || name
            .split_once("-per-")
            .is_some_and(|(over, under)| simple(over) && simple(under))
}

impl Accepts {
    fn takes(&self, value: &Literal) -> bool {
        match (self, value) {
            (Accepts::Anything, _) => true,
            (Accepts::Whole(least, most), Literal::Number(number)) => {
                number.fract() == 0.0 && (*least..=*most).contains(number)
            }
            (Accepts::OneOf(names), Literal::Text(text)) => names.contains(&text.as_str()),
            (Accepts::KeywordType, Literal::Text(text)) => KEYWORD_TYPE.is_match(text),
            (Accepts::Grouping, Literal::Text(text)) => GROUPINGS.contains(&text.as_str()),
            (Accepts::Grouping, Literal::Null | Literal::Bool(_)) => true,
            (Accepts::Currency, Literal::Text(text)) => CURRENCY.is_match(text),
            (Accepts::Unit, Literal::Text(text)) => is_unit(text),
            (Accepts::TimeZone, Literal::Text(text)) => is_time_zone(text),
            _ => false,
        }
    }
}

fn digit_option(key: &str) -> Accepts {
    match key {
        "minimumIntegerDigits" | "minimumSignificantDigits" | "maximumSignificantDigits" => Accepts::Whole(1.0, 21.0),
        "minimumFractionDigits" | "maximumFractionDigits" => Accepts::Whole(0.0, 100.0),
        "roundingIncrement" => Accepts::Whole(1.0, 1.0),
        "roundingMode" => Accepts::OneOf(&[
            "ceil",
            "floor",
            "expand",
            "trunc",
            "halfCeil",
            "halfFloor",
            "halfExpand",
            "halfTrunc",
            "halfEven",
        ]),
        "roundingPriority" => Accepts::OneOf(&["auto", "morePrecision", "lessPrecision"]),
        "trailingZeroDisplay" => Accepts::OneOf(&["auto", "stripIfInteger"]),
        _ => Accepts::Anything,
    }
}

fn number_option(key: &str) -> Accepts {
    match key {
        "numberingSystem" => Accepts::KeywordType,
        "style" => Accepts::OneOf(&["decimal", "percent", "currency", "unit"]),
        "currency" => Accepts::Currency,
        "currencyDisplay" => Accepts::OneOf(&["code", "symbol", "narrowSymbol", "name"]),
        "currencySign" => Accepts::OneOf(&["standard", "accounting"]),
        "unit" => Accepts::Unit,
        "unitDisplay" => Accepts::OneOf(NARROW_TO_LONG),
        "notation" => Accepts::OneOf(&["standard", "scientific", "engineering", "compact"]),
        "compactDisplay" => Accepts::OneOf(&["short", "long"]),
        "useGrouping" => Accepts::Grouping,
        "signDisplay" => Accepts::OneOf(&["auto", "never", "always", "exceptZero", "negative"]),
        _ => digit_option(key),
    }
}

fn date_option(key: &str) -> Accepts {
    match key {
        "calendar" | "numberingSystem" => Accepts::KeywordType,
        "hourCycle" => Accepts::OneOf(&["h11", "h12", "h23", "h24"]),
        "timeZone" => Accepts::TimeZone,
        "weekday" | "era" | "dayPeriod" => Accepts::OneOf(NARROW_TO_LONG),
        "year" | "day" | "hour" | "minute" | "second" => Accepts::OneOf(NUMERIC),
        "month" => Accepts::OneOf(&["2-digit", "numeric", "narrow", "short", "long"]),
        "fractionalSecondDigits" => Accepts::Whole(1.0, 3.0),
        "timeZoneName" => Accepts::OneOf(&[
            "short",
            "long",
            "shortOffset",
            "longOffset",
            "shortGeneric",
            "longGeneric",
        ]),
        "formatMatcher" => Accepts::OneOf(&["basic", "best fit"]),
        "dateStyle" | "timeStyle" => Accepts::OneOf(DATE_STYLES),
        _ => Accepts::Anything,
    }
}

fn option_of(kind: &str, key: &str) -> Accepts {
    match (kind, key) {
        (_, "localeMatcher") => Accepts::OneOf(&["lookup", "best fit"]),
        ("NumberFormat", _) => number_option(key),
        ("DateTimeFormat", _) => date_option(key),
        ("Collator", "usage") => Accepts::OneOf(&["sort", "search"]),
        ("Collator", "collation") | ("RelativeTimeFormat", "numberingSystem") => Accepts::KeywordType,
        ("Collator", "caseFirst") => Accepts::OneOf(&["upper", "lower", "false"]),
        ("Collator", "sensitivity") => Accepts::OneOf(&["base", "accent", "case", "variant"]),
        ("DisplayNames" | "ListFormat" | "RelativeTimeFormat", "style") => Accepts::OneOf(NARROW_TO_LONG),
        ("DisplayNames", "type") => {
            Accepts::OneOf(&["language", "region", "script", "currency", "calendar", "dateTimeField"])
        }
        ("DisplayNames", "fallback") => Accepts::OneOf(&["code", "none"]),
        ("DisplayNames", "languageDisplay") => Accepts::OneOf(&["dialect", "standard"]),
        ("ListFormat", "type") => Accepts::OneOf(&["conjunction", "disjunction", "unit"]),
        ("PluralRules", "type") => Accepts::OneOf(&["cardinal", "ordinal"]),
        ("PluralRules", _) => digit_option(key),
        ("RelativeTimeFormat", "numeric") => Accepts::OneOf(&["always", "auto"]),
        ("Segmenter", "granularity") => Accepts::OneOf(&["grapheme", "word", "sentence"]),
        _ => Accepts::Anything,
    }
}

fn value_of<'o>(options: &'o [Field], key: &str) -> Option<&'o Literal> {
    options.iter().rfind(|(name, _)| name == key).map(|(_, value)| value)
}

fn has_ordered_digits(options: &[Field]) -> bool {
    DIGIT_RANGES.iter().all(
        |(least, most)| match (value_of(options, least), value_of(options, most)) {
            (Some(Literal::Number(least)), Some(Literal::Number(most))) => least <= most,
            _ => true,
        },
    )
}

/// The options that need each other, or shut each other out.
fn fit_together(kind: &str, options: &[Field]) -> bool {
    let has = |key: &str| value_of(options, key).is_some();
    match kind {
        "DateTimeFormat" => {
            let styled = has("dateStyle") || has("timeStyle");
            has("timeZone") && !(styled && DATE_PARTS.iter().any(|part| has(part)))
        }
        "DisplayNames" => has("type"),
        "NumberFormat" => {
            let style = value_of(options, "style").and_then(Literal::text);
            has_ordered_digits(options)
                && (style != Some("currency") || has("currency"))
                && (style != Some("unit") || has("unit"))
        }
        "PluralRules" => has_ordered_digits(options),
        _ => true,
    }
}

/// `constructs`: the constructor takes the options. The first three also work without `new`.
pub fn constructs(kind: &str, with_new: bool, options: &[Field]) -> bool {
    (with_new || matches!(kind, "Collator" | "DateTimeFormat" | "NumberFormat"))
        && options.iter().all(|(key, value)| option_of(kind, key).takes(value))
        && fit_together(kind, options)
}
