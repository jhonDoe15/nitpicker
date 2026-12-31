//! The qualified and bare names a moved source file changes, and their rewriting inside identities and messages.
use super::Map;
use crate::compare::request::Pairs;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const EXTENSIONS: [&str; 5] = ["java", "kt", "groovy", "scala", "py"];
const PYTHON_PACKAGE: &str = "__init__";

fn pattern(cell: &'static str) -> Regex {
    Regex::new(cell).expect("pattern")
}

fn extension_of(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    EXTENSIONS.into_iter().find(|known| *known == extension)
}

fn is_identifier(segment: &str) -> bool {
    let mut characters = segment.chars();
    characters.next().is_some_and(|first| first.is_ascii_alphabetic() || "_$".contains(first))
        && characters.all(|next| next.is_ascii_alphanumeric() || "_$".contains(next))
}

/// Each `from` with the one `to` all pairs agree on.
pub fn agreed_pairs(pairs: impl Iterator<Item = (String, String)>) -> Map {
    let mut moves: HashMap<String, Option<String>> = HashMap::new();
    for (from, to) in pairs {
        match moves.get_mut(&from) {
            Some(known) if known.as_ref() != Some(&to) => *known = None,
            Some(_) => {}
            None => {
                moves.insert(from, Some(to));
            }
        }
    }
    moves.into_iter().filter_map(|(from, to)| Some((from, to?))).collect()
}

pub fn qualified_name_moves(renames: &Pairs, skip: &HashSet<String>) -> Map {
    let pairs = (renames.iter())
        .filter(|(old, _)| !skip.contains(old))
        .flat_map(|(old, new)| name_pairs(old, new, true, &HashSet::new()));
    let mut agreed = agreed_pairs(pairs);
    agreed.retain(|from, _| from.contains('.'));
    agreed
}

pub fn bare_file_moves(
    renames: &Pairs,
    skip: &HashSet<String>,
    package_dirs: &HashSet<String>,
) -> HashMap<String, (String, String)> {
    (renames.iter())
        .filter(|(old, _)| !skip.contains(old))
        .filter_map(|(old, new)| {
            let pair = name_pairs(old, new, false, package_dirs)
                .into_iter()
                .find(|(from, _)| !from.contains('.'))?;
            Some((old.clone(), pair))
        })
        .collect()
}

pub fn package_moves(old: &str, new: &str) -> Map {
    let package = |name: &str| name.rsplit_once('.').map(|(package, _)| package.to_string());
    (name_pairs(old, new, false, &HashSet::new()).into_iter())
        .filter_map(|(from, to)| Some((package(&from)?, package(&to)?)))
        .filter(|(from, to)| from != to)
        .collect()
}

fn name_segments<'p>(path: &'p str, extension: &str) -> Vec<&'p str> {
    let mut segments: Vec<&str> = path[..path.len() - extension.len() - 1].split('/').collect();
    if extension == "py" && segments.last() == Some(&PYTHON_PACKAGE) {
        segments.pop();
    }
    segments
}

fn name_pairs(old: &str, new: &str, facades: bool, package_dirs: &HashSet<String>) -> Pairs {
    let Some(extension) = extension_of(old).filter(|extension| extension_of(new) == Some(extension)) else {
        return Vec::new();
    };
    let (from, to) = (name_segments(old, extension), name_segments(new, extension));
    let mut pairs: Pairs = if from.len() == 1 {
        top_level_pairs(from[0], &to, package_dirs, extension, new)
    } else {
        (0..from.len() - 1)
            .filter_map(|index| pair_at(&from, &to, from.len() - index))
            .filter(|(left, right)| left != right)
            .collect()
    };
    if facades && extension == "kt" {
        let extra: Pairs = (pairs.iter())
            .map(|(left, right)| (format!("{left}Kt"), format!("{right}Kt")))
            .collect();
        pairs.extend(extra);
    }
    pairs
}

fn top_level_pairs(name: &str, to: &[&str], dirs: &HashSet<String>, extension: &str, new: &str) -> Pairs {
    let rest = (extension == "py").then(|| package_rooted(to, dirs, new)).flatten();
    match rest {
        Some(rest) if rest.iter().all(|segment| is_identifier(segment)) && !(rest.len() == 1 && rest[0] == name) => {
            vec![(name.to_string(), rest.join("."))]
        }
        _ => Vec::new(),
    }
}

fn package_rooted<'t, 's>(to: &'t [&'s str], packages: &HashSet<String>, new: &str) -> Option<&'t [&'s str]> {
    let is_package = new.rsplit('/').next() == Some("__init__.py");
    let checked = if is_package { to.len() } else { to.len().saturating_sub(1) };
    let dirs: Vec<String> = (0..checked).map(|index| to[..=index].join("/")).collect();
    let start = if dirs.is_empty() {
        0
    } else {
        dirs.iter().position(|directory| packages.contains(directory))?
    };
    dirs[start..].iter().all(|directory| packages.contains(directory)).then(|| &to[start..])
}

fn pair_at(from: &[&str], to: &[&str], length: usize) -> Option<(String, String)> {
    let old_root = &from[..from.len() - length];
    let new_root = matching_root(old_root, to, from[from.len() - length])?;
    let old_name = &from[from.len() - length..];
    let new_name = &to[new_root.min(to.len())..];
    (old_name.iter().chain(new_name).all(|segment| is_identifier(segment)))
        .then(|| (old_name.join("."), new_name.join(".")))
}

fn shared_prefix<'s>(left: impl Iterator<Item = &'s &'s str>, right: impl Iterator<Item = &'s &'s str>) -> usize {
    left.zip(right).take_while(|(a, b)| a == b).count()
}

fn matching_root(old_root: &[&str], to: &[&str], first: &str) -> Option<usize> {
    if old_root.is_empty() {
        let kept: Vec<usize> = (0..to.len()).filter(|&length| to[length] == first).collect();
        return Some(if kept.len() == 1 { kept[0] } else { 0 });
    }
    let shared: Vec<usize> = (0..to.len())
        .map(|length| shared_prefix(old_root.iter().rev(), to[..length].iter().rev()))
        .collect();
    let best = shared.iter().copied().max().unwrap_or(0);
    if best == 0 {
        let starts_alike = shared_prefix(old_root.iter(), to.iter()) > 0;
        return (starts_alike && old_root.len() < to.len()).then_some(old_root.len());
    }
    let winners: Vec<usize> = (0..to.len()).filter(|&length| shared[length] == best).collect();
    (winners.len() == 1).then(|| winners[0])
}

static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[A-Za-z_$][0-9A-Za-z_$]*(?:[./][A-Za-z_$][0-9A-Za-z_$]*)*"));

/// The dotted or slashed names in `text`: two segments at least, not glued to a word or a path before them.
fn qualified_tokens(text: &str) -> Vec<(usize, usize)> {
    let glued = |at: usize| {
        at > 0 && {
            let before = text.as_bytes()[at - 1];
            before.is_ascii_alphanumeric() || b"_$./".contains(&before)
        }
    };
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(token) = TOKEN.find_at(text, from) {
        if !glued(token.start()) && token.as_str().contains(['.', '/']) {
            found.push((token.start(), token.end()));
            from = token.end();
        } else {
            from = token.start() + 1;
        }
    }
    found
}

pub fn remap_qualified(text: &str, moves: &Map, packages: &Map) -> String {
    if moves.is_empty() && packages.is_empty() {
        return text.to_string();
    }
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    for (index, (start, end)) in qualified_tokens(text).into_iter().enumerate() {
        let token = &text[start..end];
        let remapped = remap_token(token, moves)
            .or_else(|| (index == 0).then(|| remap_package(token, packages)).flatten());
        if let Some(remapped) = remapped {
            result.push_str(&text[copied..start]);
            result.push_str(&remapped);
            copied = end;
        }
    }
    result.push_str(&text[copied..]);
    result
}

fn separator_of(token: &str) -> char {
    if token.contains('/') { '/' } else { '.' }
}

fn boundaries(token: &str) -> impl Iterator<Item = usize> {
    token.match_indices(['.', '/', '$']).map(|(at, _)| at)
}

fn remap_token(token: &str, moves: &Map) -> Option<String> {
    static DESCRIPTOR: LazyLock<Regex> = LazyLock::new(|| pattern("^[BCDFIJSZ]*L"));
    let descriptor = (token.contains('/'))
        .then(|| DESCRIPTOR.find(token))
        .flatten()
        .map_or("", |found| found.as_str());
    let ends = |token: &str| std::iter::once(token.len()).chain(boundaries(token)).collect::<Vec<_>>();
    let remapped = remap_prefix(token, moves, ends(token));
    if remapped.is_some() || descriptor.is_empty() {
        return remapped;
    }
    let inner = &token[descriptor.len()..];
    remap_prefix(inner, moves, ends(inner)).map(|inner| format!("{descriptor}{inner}"))
}

fn remap_package(token: &str, packages: &Map) -> Option<String> {
    let separator = separator_of(token);
    let ends = boundaries(token).filter(|&end| token[end..].starts_with(separator)).collect();
    remap_prefix(token, packages, ends)
}

fn remap_prefix(token: &str, moves: &Map, mut ends: Vec<usize>) -> Option<String> {
    let separator = separator_of(token);
    let other = if separator == '/' { '.' } else { '/' };
    ends.sort_unstable_by(|a, b| b.cmp(a));
    ends.into_iter().find_map(|end| {
        let key = &token[..end];
        if key.contains('$') || key.contains(other) {
            return None;
        }
        let moved = moves.get(&key.replace('/', "."))?;
        Some(format!("{}{}", moved.replace('.', &separator.to_string()), &token[end..]))
    })
}

fn remap_subject(text: &str, bare: &Map) -> String {
    static SUBJECT: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^((?:[0-9A-Za-z_-]+:)*)([A-Za-z_$][0-9A-Za-z_$]*)"));
    static NAMING: LazyLock<Regex> = LazyLock::new(|| pattern("(?:^|:)(?:class|test|module-cycle):$"));
    let Some(found) = SUBJECT.captures(text) else { return text.to_string() };
    let (whole, prefix, name) = (&found[0], &found[1], &found[2]);
    let rest = &text[whole.len()..];
    let ends_well = rest.is_empty() || rest.starts_with(['#', '$']);
    let named = NAMING.is_match(prefix) || (!rest.is_empty() && matches!(prefix, "" | "cov:"));
    match bare.get(name) {
        Some(renamed) if ends_well && named => format!("{prefix}{renamed}{rest}"),
        _ => text.to_string(),
    }
}

pub fn remap_bare(text: &str, bare: &Map) -> String {
    static DESCRIPTOR: LazyLock<Regex> = LazyLock::new(|| pattern(r"L([A-Za-z_$][0-9A-Za-z_$]*);"));
    if bare.is_empty() {
        return text.to_string();
    }
    let subject = remap_subject(text, bare);
    if !subject.contains('(') {
        return subject;
    }
    DESCRIPTOR
        .replace_all(&subject, |found: &regex::Captures| {
            let start = found.get(0).expect("the match").start();
            let inside = start > 0 && b"(;[BCDFIJSZ)".contains(&subject.as_bytes()[start - 1]);
            match bare.get(&found[1]).filter(|_| inside) {
                Some(renamed) => format!("L{};", renamed.replace('.', "/")),
                None => found[0].to_string(),
            }
        })
        .into_owned()
}
