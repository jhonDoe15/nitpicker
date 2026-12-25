//! Path text as the TypeScript compiler handles it: forward slashes, a root, components reduced without the file
//! system, so that `a/../b` names `b` whether `a` exists or not.

pub fn slashes(path: &str) -> String {
    path.replace('\\', "/")
}

pub fn root_length(path: &str) -> usize {
    let bytes = path.as_bytes();
    match bytes {
        [] => 0,
        [b'/', b'/', ..] => path[2..].find('/').map_or(path.len(), |found| found + 3),
        [b'/', ..] => 1,
        [letter, b':', b'/', ..] if letter.is_ascii_alphabetic() => 3,
        [letter, b':'] if letter.is_ascii_alphabetic() => 2,
        _ => 0,
    }
}

pub fn is_rooted(path: &str) -> bool {
    root_length(path) > 0
}

/// `./x`, `../x`, `.` or `..`.
pub fn is_relative(name: &str) -> bool {
    let rest = name.strip_prefix("..").or_else(|| name.strip_prefix('.'));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\'))
}

pub fn has_trailing_separator(path: &str) -> bool {
    path.ends_with('/') || path.ends_with('\\')
}

pub fn with_trailing_separator(path: &str) -> String {
    if has_trailing_separator(path) {
        path.to_string()
    } else {
        format!("{path}/")
    }
}

fn without_trailing_separator(path: &str) -> &str {
    if path.len() > 1 && has_trailing_separator(path) {
        &path[..path.len() - 1]
    } else {
        path
    }
}

pub fn combine(base: &str, relative: &str) -> String {
    let base = slashes(base);
    let relative = slashes(relative);
    match (base.is_empty(), relative.is_empty()) {
        (_, true) => base,
        (true, false) => relative,
        _ if is_rooted(&relative) => relative,
        _ => format!("{}{relative}", with_trailing_separator(&base)),
    }
}

/// The root, then every part after it; a trailing separator leaves no empty last part.
pub fn components(path: &str) -> Vec<String> {
    let path = slashes(path);
    let root = root_length(&path);
    let mut parts: Vec<String> = path[root..].split('/').map(String::from).collect();
    if parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    std::iter::once(path[..root].to_string()).chain(parts).collect()
}

fn reduced(parts: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for (index, part) in parts.into_iter().enumerate() {
        if index == 0 {
            kept.push(part);
            continue;
        }
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if kept.len() > 1 && kept.last().is_some_and(|last| last != "..") {
                kept.pop();
                continue;
            }
            if kept.len() == 1 && !kept[0].is_empty() {
                continue;
            }
        }
        kept.push(part);
    }
    kept
}

pub fn from_components(parts: &[String]) -> String {
    let Some((root, rest)) = parts.split_first() else {
        return String::new();
    };
    let root = if root.is_empty() {
        String::new()
    } else {
        with_trailing_separator(root)
    };
    format!("{root}{}", rest.join("/"))
}

/// Whether the text has `//`, or a `.` or `..` part, which `simpleNormalizePath` cannot leave as it is.
fn has_relative_part(path: &str) -> bool {
    path.contains("//") || path.split('/').any(|part| part == "." || part == "..")
}

/// `simpleNormalizePath`: the text with `/./` and a leading `./` dropped, when nothing else needs reducing.
fn simple(path: &str) -> Option<String> {
    if !has_relative_part(path) {
        return Some(path.to_string());
    }
    let simplified = path.replace("/./", "/");
    let simplified = simplified.strip_prefix("./").map_or(simplified.clone(), String::from);
    (simplified != path && !has_relative_part(&simplified)).then_some(simplified)
}

fn without_trailing(path: String) -> String {
    if path.len() > 1 && has_trailing_separator(&path) {
        path[..path.len() - 1].to_string()
    } else {
        path
    }
}

/// `getNormalizedAbsolutePath`, step by step as the compiler writes it, separators and all.
pub fn absolute(path: &str, base: &str) -> String {
    let mut root = root_length(path);
    let path = if root == 0 && !base.is_empty() {
        let combined = combine(base, path);
        root = root_length(&combined);
        combined
    } else {
        slashes(path)
    };
    if let Some(simple) = simple(&path) {
        return if simple.len() > root {
            without_trailing(simple)
        } else {
            simple
        };
    }
    let bytes = path.as_bytes();
    let length = bytes.len();
    let mut normalized: Option<String> = None;
    let (mut index, mut up_to, mut seen) = (root, root, root != 0);
    while index < length {
        let mut start = index;
        while bytes[index] == b'/' && index + 1 < length {
            index += 1;
        }
        if index > start {
            normalized.get_or_insert_with(|| path[..start.saturating_sub(1)].to_string());
            start = index;
        }
        let end = bytes
            .iter()
            .skip(index + 1)
            .position(|byte| *byte == b'/')
            .map_or(length, |found| found + index + 1);
        let segment = &path[start..end];
        if segment == "." {
            normalized.get_or_insert_with(|| path[..up_to].to_string());
        } else if segment == ".." {
            match normalized.as_mut() {
                _ if !seen => match normalized.as_mut() {
                    Some(kept) => kept.push_str(if kept.len() == root { ".." } else { "/.." }),
                    None => up_to = index + 2,
                },
                None if up_to >= 2 => {
                    let last = bytes[..up_to - 1].iter().rposition(|byte| *byte == b'/').unwrap_or(0);
                    normalized = Some(path[..root.max(last)].to_string());
                }
                None => normalized = Some(path[..up_to].to_string()),
                Some(kept) => {
                    *kept = kept
                        .rfind('/')
                        .map_or_else(|| path[..root].to_string(), |slash| kept[..root.max(slash)].to_string());
                    if kept.len() == root {
                        seen = root != 0;
                    }
                }
            }
        } else if let Some(kept) = normalized.as_mut() {
            if kept.len() != root {
                kept.push('/');
            }
            seen = true;
            kept.push_str(segment);
        } else {
            seen = true;
            up_to = end;
        }
        index = end + 1;
    }
    normalized.unwrap_or_else(|| {
        if length > root {
            without_trailing(path.clone())
        } else {
            path.clone()
        }
    })
}

/// `normalizePath`: `.` and `..` reduced; a trailing separator stays.
pub fn normalize(path: &str) -> String {
    let path = slashes(path);
    if let Some(simple) = simple(&path) {
        return simple;
    }
    let found = absolute(&path, "");
    if !found.is_empty() && has_trailing_separator(&path) {
        with_trailing_separator(&found)
    } else {
        found
    }
}

pub fn directory(path: &str) -> String {
    let path = slashes(path);
    let root = root_length(&path);
    if root == path.len() {
        return path;
    }
    let path = without_trailing_separator(&path);
    let cut = path.rfind('/').map_or(0, |found| found).max(root);
    path[..cut].to_string()
}

pub fn base_name(path: &str) -> String {
    let path = slashes(path);
    let root = root_length(&path);
    if root == path.len() {
        return String::new();
    }
    let path = without_trailing_separator(&path);
    let start = path.rfind('/').map_or(0, |found| found + 1).max(root_length(path));
    path[start..].to_string()
}

pub fn extension_is(path: &str, extension: &str) -> bool {
    path.len() > extension.len() && path.ends_with(extension)
}

/// Whether `child` lies in `parent` or is it, comparing reduced components.
pub fn contains(parent: &str, child: &str) -> bool {
    if parent == child {
        return true;
    }
    let parent = reduced(components(parent));
    let child = reduced(components(child));
    child.len() >= parent.len()
        && parent.iter().zip(&child).enumerate().all(|(index, (one, other))| {
            if index == 0 {
                one.eq_ignore_ascii_case(other)
            } else {
                one == other
            }
        })
}

pub fn file_exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|found| found.is_file())
}

pub fn directory_exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|found| found.is_dir())
}

/// `getRelativePathFromDirectory`: the way from `from` to `to`, without a leading `./`.
pub fn relative(from: &str, to: &str) -> String {
    let from = reduced(components(from));
    let to = reduced(components(to));
    if from.first() != to.first() {
        return from_components(&to);
    }
    let shared = from
        .iter()
        .zip(&to)
        .skip(1)
        .take_while(|(one, other)| one == other)
        .count()
        + 1;
    let ups = std::iter::repeat_n("..".to_string(), from.len() - shared);
    ups.chain(to[shared..].iter().cloned()).collect::<Vec<_>>().join("/")
}

/// `sys.readFile`: the text of the file, decoded by its byte order mark, invalid bytes replaced.
pub fn read_text(path: &str) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let units = |high: usize| -> String {
        let pairs = bytes[2..].chunks_exact(2);
        let codes: Vec<u16> = pairs
            .map(|pair| u16::from(pair[high]) << 8 | u16::from(pair[1 - high]))
            .collect();
        String::from_utf16_lossy(&codes)
    };
    Some(match bytes.as_slice() {
        [0xFE, 0xFF, ..] => units(0),
        [0xFF, 0xFE, ..] => units(1),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    })
}
