//! `a & !b | c`: whether the values of a project fulfil a condition of the policy.
use super::Values;
use crate::typescript::lint_policy::json::Json;

/// A name holds when its value is `true`, a text or a list with items.
fn is_set(name: &str, values: &Values) -> Result<bool, String> {
    match values.of(name)? {
        Json::List(items) => Ok(!items.is_empty()),
        value if value.is("true") || value.text().is_some() => Ok(true),
        value if value.is("false") || value.is("null") => Ok(false),
        _ => Err(format!(
            "the lint policy asks whether {name} holds, which is no list, text or boolean"
        )),
    }
}

fn all_hold(names: &str, values: &Values) -> Result<bool, String> {
    for name in names.split(" & ") {
        let is_wanted = !name.starts_with('!');
        if is_set(name.trim_start_matches('!'), values)? != is_wanted {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn holds(condition: &str, values: &Values) -> Result<bool, String> {
    for names in condition.split(" | ") {
        if all_hold(names, values)? {
            return Ok(true);
        }
    }
    Ok(false)
}
