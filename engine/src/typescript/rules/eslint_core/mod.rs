//! ESLint 10.9.1 core rules the preset enables that oxlint has no identical native rule for, ported (MIT): they ran
//! as JS plugin rules in oxlint. The engine names them `eslint/<rule>` and reports them under ESLint's own id.
//! Options come per file as the JSON setting `eslint/<rule>.options`, the rule's options array.
mod caught_error;
mod dupe_args;
mod octal;
mod restricted_syntax;

use super::Context;
use serde_json::Value as Json;

pub const RULES: [(&str, super::Rule); 4] = [
    ("eslint/no-dupe-args", dupe_args::check),
    ("eslint/no-octal", octal::check),
    ("eslint/no-restricted-syntax", restricted_syntax::check),
    ("eslint/preserve-caught-error", caught_error::check),
];

/// The rule's options for this file, `None` when the file's configuration does not turn the rule on.
fn options(context: &Context, rule: &str) -> Option<Vec<Json>> {
    let text = context.setting(&format!("{rule}.options"))?;
    match serde_json::from_str(text).ok()? {
        Json::Array(list) => Some(list),
        _ => None,
    }
}
