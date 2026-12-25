//! `shared/literals/repeated-literal-exemptions`: the limits and the texts a repeated literal may be.
use regex::Regex;
use std::sync::LazyLock;

pub const MINIMUM_LENGTH: usize = 5;
pub const MAXIMUM_USES: usize = 2;
pub const TRANSLATION_CALLS: [&str; 19] = [
    "_",
    "__",
    "_t",
    "t",
    "$t",
    "translate",
    "formatMessage",
    "getMessage",
    "getString",
    "getTranslations",
    "getFixedT",
    "useTranslation",
    "useTranslations",
    "gettext",
    "ngettext",
    "pgettext",
    "lazy_gettext",
    "gettext_lazy",
    "gettext_noop",
];
pub const DISCRIMINANT_KEYS: [&str; 4] = ["type", "kind", "tag", "variant"];
const IDIOMATIC_TEXTS: [&str; 19] = [
    "utf-8",
    "utf8",
    "ascii",
    "latin-1",
    "utf-16",
    "store_true",
    "store_false",
    "store_const",
    "append",
    "append_const",
    "count",
    "version",
    "extend",
    "GET",
    "POST",
    "PUT",
    "PATCH",
    "DELETE",
    "OPTIONS",
];

static MIME_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+/[a-z0-9.+*-]+$").expect("pattern"));
static TIME_FORMAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:%[A-Za-z]|[-:/ T.,_])+$").expect("pattern"));

pub fn is_idiomatic_text(text: &str) -> bool {
    IDIOMATIC_TEXTS.contains(&text) || MIME_TYPE.is_match(text) || (text.contains('%') && TIME_FORMAT.is_match(text))
}
