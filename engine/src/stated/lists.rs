use super::facts::{Family, Listed, Stated};
use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "restated-list";

const EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn joined(from: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

pub fn stem(file: &str) -> &str {
    file.rsplit_once('.')
        .filter(|(_, extension)| EXTENSIONS.contains(extension))
        .map_or(file, |(stem, _)| stem)
}

fn imports(from: &Stated, to: &Stated) -> bool {
    match from.family {
        Family::Script => from
            .imports
            .iter()
            .filter(|specifier| specifier.starts_with('.'))
            .any(|specifier| {
                joined(&from.file, specifier).is_some_and(|target| {
                    stem(&target) == stem(&to.file) || format!("{target}/index") == stem(&to.file)
                })
            }),
        Family::Java => {
            let wanted = format!("{}/", stem_java(&to.file));
            from.imports.iter().any(|name| {
                let path = format!("{}/", name.replace('.', "/"));
                path.split_inclusive('/').count() > 1 && wanted.ends_with(&format!("/{path}"))
            }) || from.file.rsplit_once('/').map(|(folder, _)| folder)
                == to.file.rsplit_once('/').map(|(folder, _)| folder)
        }
        Family::Rust => false,
    }
}

fn stem_java(file: &str) -> &str {
    file.strip_suffix(".java").unwrap_or(file)
}

fn linked(left: &Stated, right: &Stated) -> bool {
    left.file == right.file || imports(left, right) || imports(right, left)
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let mut sources: BTreeMap<(Family, &str, &[String]), Vec<(&Stated, &Listed)>> = BTreeMap::new();
    for stated in files {
        for source in &stated.sources {
            let key = (stated.family, stated.package.as_str(), source.values.as_slice());
            sources.entry(key).or_default().push((stated, source));
        }
    }
    let mut found = Vec::new();
    for stated in files {
        for copy in &stated.restatements {
            let key = (stated.family, stated.package.as_str(), copy.values.as_slice());
            let source = sources
                .get(&key)
                .and_then(|held| held.iter().find(|(owner, _)| linked(stated, owner)));
            if let Some((owner, source)) = source {
                let message = format!(
                    "`{}` writes out the same {} values as `{}` ({}:{}). Derive one from the other so \
                     they cannot differ.",
                    copy.name,
                    copy.values.len(),
                    source.name,
                    owner.file,
                    source.line
                );
                found.push(super::finding(
                    &stated.file,
                    (copy.line, copy.column),
                    RULE,
                    copy.name.clone(),
                    message,
                ));
            }
        }
    }
    found
}
