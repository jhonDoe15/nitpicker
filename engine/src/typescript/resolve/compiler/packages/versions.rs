//! `VersionRange` of the compiler, tested against the compiler version the JavaScript rules run (6.0.3), for
//! `typesVersions` keys and `types@<range>` export conditions.

/// A version as major, minor, patch and whether it is a prerelease; 6.0.3 has no prerelease, so any prerelease of
/// the same numbers sorts below it.
type Version = (u64, u64, u64, bool);

const COMPILER: Version = (6, 0, 3, false);

fn key(version: Version) -> (u64, u64, u64, u8) {
    (version.0, version.1, version.2, u8::from(!version.3))
}

struct Partial {
    version: Version,
    major: String,
    minor: String,
    patch: String,
}

fn wild(part: &str) -> bool {
    matches!(part, "*" | "x" | "X")
}

fn number(part: &str) -> Option<u64> {
    if wild(part) || part == "0" {
        return Some(0);
    }
    (!part.starts_with('0') && !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| part.parse().ok())
        .flatten()
}

fn identifiers(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '.')
}

fn partial(text: &str) -> Option<Partial> {
    let (core, build) = text
        .split_once('+')
        .map_or((text, None), |(core, build)| (core, Some(build)));
    if build.is_some_and(|build| !identifiers(build)) {
        return None;
    }
    let mut pieces = core.splitn(3, '.');
    let major = pieces.next()?.to_string();
    let minor = pieces.next().map(String::from);
    let rest = pieces.next();
    let (patch, prerelease) = match rest {
        Some(rest) => match rest.split_once('-') {
            Some((patch, prerelease)) => (Some(patch.to_string()), Some(prerelease)),
            None => (Some(rest.to_string()), None),
        },
        None => (None, None),
    };
    if prerelease.is_some_and(|prerelease| !identifiers(prerelease))
        || (build.is_some() || prerelease.is_some()) && patch.is_none()
    {
        return None;
    }
    let minor = minor.unwrap_or_else(|| "*".into());
    let patch = patch.unwrap_or_else(|| "*".into());
    let values = [number(&major)?, number(&minor)?, number(&patch)?];
    let version = if wild(&major) {
        (0, 0, 0, prerelease.is_some())
    } else if wild(&minor) {
        (values[0], 0, 0, prerelease.is_some())
    } else if wild(&patch) {
        (values[0], values[1], 0, prerelease.is_some())
    } else {
        (values[0], values[1], values[2], prerelease.is_some())
    };
    Some(Partial {
        version,
        major,
        minor,
        patch,
    })
}

fn bumped(version: Version, field: u8) -> Version {
    match field {
        0 => (version.0 + 1, 0, 0, false),
        1 => (version.0, version.1 + 1, 0, false),
        _ => (version.0, version.1, version.2 + 1, false),
    }
}

fn pre(version: Version) -> Version {
    (version.0, version.1, version.2, true)
}

type Comparator = (&'static str, Version);

fn comparators(operator: &str, text: &str, found: &mut Vec<Comparator>) -> bool {
    let Some(Partial {
        version,
        major,
        minor,
        patch,
    }) = partial(text)
    else {
        return false;
    };
    if wild(&major) {
        if operator == "<" || operator == ">" {
            found.push(("<", (0, 0, 0, false)));
        }
        return true;
    }
    let loose = wild(&minor) || wild(&patch);
    match operator {
        "~" => found.extend([
            (">=", version),
            ("<", bumped(version, if wild(&minor) { 0 } else { 1 })),
        ]),
        "^" => {
            let field = if version.0 > 0 || wild(&minor) {
                0
            } else if version.1 > 0 || wild(&patch) {
                1
            } else {
                2
            };
            found.extend([(">=", version), ("<", bumped(version, field))]);
        }
        "<" => found.push(("<", if loose { pre(version) } else { version })),
        ">=" => found.push((">=", if loose { pre(version) } else { version })),
        "<=" | ">" => {
            let flipped = if operator == "<=" { "<" } else { ">=" };
            found.push(if wild(&minor) {
                (flipped, pre(bumped(version, 0)))
            } else if wild(&patch) {
                (flipped, pre(bumped(version, 1)))
            } else if operator == "<=" {
                ("<=", version)
            } else {
                (">", version)
            });
        }
        "=" | "" if loose => found.extend([
            (">=", pre(version)),
            ("<", pre(bumped(version, if wild(&minor) { 0 } else { 1 }))),
        ]),
        "=" | "" => found.push(("=", version)),
        _ => return false,
    }
    true
}

fn simple(text: &str) -> Option<(&str, &str)> {
    let operator = ["<=", ">=", "~", "^", "<", ">", "="]
        .into_iter()
        .find(|operator| text.starts_with(operator))
        .unwrap_or("");
    let rest = text[operator.len()..].trim_start();
    let valid = !rest.is_empty()
        && rest
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-+.*".contains(character));
    valid.then_some((operator, rest))
}

fn alternative(range: &str) -> Option<Vec<Comparator>> {
    let mut found = Vec::new();
    let words: Vec<&str> = range.split_whitespace().collect();
    if let [left, "-", right] = words.as_slice() {
        let (left, right) = (partial(left)?, partial(right)?);
        if !wild(&left.major) {
            found.push((">=", left.version));
        }
        if !wild(&right.major) {
            found.push(if wild(&right.minor) {
                ("<", bumped(right.version, 0))
            } else if wild(&right.patch) {
                ("<", bumped(right.version, 1))
            } else {
                ("<=", right.version)
            });
        }
        return Some(found);
    }
    for word in words {
        let (operator, text) = simple(word)?;
        if !comparators(operator, text, &mut found) {
            return None;
        }
    }
    Some(found)
}

fn holds((operator, operand): &Comparator) -> bool {
    let (left, right) = (key(COMPILER), key(*operand));
    match *operator {
        "<" => left < right,
        "<=" => left <= right,
        ">" => left > right,
        ">=" => left >= right,
        _ => left == right,
    }
}

/// Whether the range parses and the compiler version satisfies it.
pub fn matches(range: &str) -> bool {
    let mut alternatives = Vec::new();
    for range in range.trim().split("||") {
        if range.is_empty() {
            continue;
        }
        let Some(found) = alternative(range.trim()) else {
            return false;
        };
        alternatives.push(found);
    }
    alternatives.is_empty() || alternatives.iter().any(|comparators| comparators.iter().all(holds))
}
