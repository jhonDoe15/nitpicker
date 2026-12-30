//! `needless-parameter` (#5045): a parameter that no caller chooses. Judged only when every caller is known: it is
//! optional and no call passes it, or every call passes one constant and the body branches on it.
use super::{Argument, Call, Function, Parameter};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Deserialize, Serialize)]
pub struct Needless {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub parameter: String,
    /// The constant every call passes; none when no call passes anything.
    pub value: Option<String>,
    pub calls: usize,
    pub exported: bool,
}

/// Whether a constant reads the same value everywhere. A dotted name may be a different enum in each file, and
/// `undefined` picks the parameter's default instead of being the value.
fn written_out(value: &str) -> bool {
    matches!(value, "true" | "false" | "null") || value.starts_with(['\'', '"', '`', '-']) || {
        value.starts_with(|first: char| first.is_ascii_digit())
    }
}

/// What every call gives at `position`: nothing at all, or one constant. A spread may give anything.
fn given(calls: &[Call], position: usize, parameter: &Parameter) -> Option<Option<String>> {
    if parameter.name.starts_with(['{', '[']) {
        return None;
    }
    let spread = calls
        .iter()
        .any(|call| call.args.iter().take(position + 1).any(|a| *a == Argument::Spread));
    if spread {
        return None;
    }
    let mut passed = calls.iter().map(|call| call.args.get(position));
    if parameter.optional && passed.clone().all(|argument| argument.is_none()) {
        return Some(None);
    }
    let Some(Some(Argument::Constant { value })) = passed.next() else {
        return None;
    };
    let same = passed.all(|argument| matches!(argument, Some(Argument::Constant { value: other }) if other == value));
    (parameter.tested && same && written_out(value)).then(|| Some(value.to_string()))
}

fn judged(function: &Function) -> impl Iterator<Item = Needless> {
    let parameters = function.params.iter().enumerate();
    parameters.filter_map(|(position, parameter)| {
        let value = given(&function.calls, position, parameter)?;
        if value.is_none() && parameter.bag && function.exported {
            return None;
        }
        Some(Needless {
            file: function.file.clone(),
            line: function.line,
            name: function.name.clone(),
            parameter: parameter.name.clone(),
            value,
            calls: function.calls.len(),
            exported: function.exported,
        })
    })
}

pub fn parameters(functions: &[Function], tests: &HashSet<&str>) -> Vec<Needless> {
    let open = |function: &&Function| {
        function.incomplete.is_none()
            && !function.shaped
            && function.calls.len() > 1
            && function.calls.iter().any(|call| !call.test)
            && !tests.contains(function.file.as_str())
    };
    functions.iter().filter(open).flat_map(judged).collect()
}
