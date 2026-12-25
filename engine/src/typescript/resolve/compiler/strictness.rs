//! Whether a `tsconfig.json` turns strict null checks on, through the configs it extends.
use super::extends::{extended_file, extended_list};
use super::{json, paths};

/// `strictNullChecks` and `strict` as the chain says them, and whether every config of it could be read.
#[derive(Default)]
struct Said {
    null_checks: Option<bool>,
    strict: Option<bool>,
    is_partial: bool,
}

fn said(file: &str, stack: &mut Vec<String>) -> Said {
    let read = paths::read_text(file)
        .map(|text| json::read(&text))
        .filter(|read| !read.broken);
    let Some(read) = read else {
        return Said {
            is_partial: true,
            ..Said::default()
        };
    };
    let base = paths::directory(file);
    let mut merged = Said::default();
    stack.push(file.to_string());
    for written in extended_list(&read.value) {
        let parent = extended_file(&written, &base);
        let found = match parent {
            Some(parent) if stack.contains(&parent) => Said::default(),
            Some(parent) => said(&parent, stack),
            None => Said {
                is_partial: true,
                ..Said::default()
            },
        };
        merged.null_checks = found.null_checks.or(merged.null_checks);
        merged.strict = found.strict.or(merged.strict);
        merged.is_partial |= found.is_partial;
    }
    stack.pop();
    let own = |key: &str| match read.value.get("compilerOptions").and_then(|options| options.get(key)) {
        Some(json::Json::Bool(value)) => Some(*value),
        _ => None,
    };
    merged.null_checks = own("strictNullChecks").or(merged.null_checks);
    merged.strict = own("strict").or(merged.strict);
    merged
}

/// `None` when the chain does not say, or a config that cannot be read may say otherwise.
pub fn null_checks(file: &str) -> Option<bool> {
    let said = said(file, &mut Vec::new());
    said.null_checks.or(said.strict.filter(|_| !said.is_partial))
}
