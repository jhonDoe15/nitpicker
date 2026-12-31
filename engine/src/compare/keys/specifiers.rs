//! Relative module specifiers inside identities, rewritten as the head snapshot spells them, and posix paths.
use super::Map;
use crate::compare::request::Pairs;
use regex::Regex;
use std::sync::LazyLock;

pub fn posix_normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    let mut normal = parts.join("/");
    if normal.is_empty() && !absolute {
        normal = ".".to_string();
    }
    if path.ends_with('/') && !normal.is_empty() {
        normal.push('/');
    }
    if absolute { format!("/{normal}") } else { normal }
}

pub fn dirname(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(at) => trimmed[..at].to_string(),
        None if path.starts_with('/') => "/".to_string(),
        None => ".".to_string(),
    }
}

/// `path.posix.relative` between two paths under one working folder.
fn relative(from: &str, to: &str) -> String {
    let resolve = |path: &str| {
        let under = if path.starts_with('/') { path.to_string() } else { format!("/\u{1}/\u{1}/{path}") };
        posix_normalize(&under).split('/').filter(|part| !part.is_empty()).map(String::from).collect::<Vec<_>>()
    };
    let (from, to) = (resolve(from), resolve(to));
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    std::iter::repeat_n("..", from.len() - shared)
        .chain(to[shared..].iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("/")
}

fn is_script(path: &str) -> bool {
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[cm]?[jt]sx?$").expect("pattern"));
    SCRIPT.is_match(path)
}

fn script_stem(path: &str) -> String {
    static STEM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:\.d)?\.[cm]?[jt]sx?$|/index(?:\.[cm]?[jt]sx?)?$").expect("pattern")
    });
    STEM.replace(path, "").into_owned()
}

pub fn stem_moves(renames: &Pairs) -> Map {
    let stems = (renames.iter())
        .filter(|(old, new)| is_script(old) && is_script(new))
        .map(|(old, new)| (script_stem(old), script_stem(new)));
    super::names::agreed_pairs(stems)
}

fn head_form(specifier: &str, directory: &str, new_directory: &str, stems: &Map) -> String {
    let resolved = posix_normalize(&format!("{directory}/{specifier}"));
    let stem = script_stem(&resolved);
    let target = stems.get(&stem).unwrap_or(&stem);
    if *target == stem && new_directory == directory {
        return specifier.to_string();
    }
    let relative = relative(new_directory, target);
    let written = if relative.starts_with('.') { relative } else { format!("./{relative}") };
    let written = if written == "./" { "." } else { &written };
    format!("{written}{}", resolved.get(stem.len()..).unwrap_or(""))
}

pub fn canonical_specifiers(text: &str, file: &str, stems: &Map, moved: Option<&str>) -> String {
    static SPECIFIER: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r#"(['"`])(\.{1,2}(?:/[^'"`\s]*)?)\1"#).expect("pattern")
    });
    let new_file = moved.unwrap_or(file);
    if !is_script(file) || !text.contains('.') || (stems.is_empty() && new_file == file) {
        return text.to_string();
    }
    let (directory, new_directory) = (dirname(file), dirname(new_file));
    SPECIFIER
        .replace_all(text, |found: &fancy_regex::Captures| {
            let quote = &found[1];
            format!("{quote}{}{quote}", head_form(&found[2], &directory, &new_directory, stems))
        })
        .into_owned()
}
