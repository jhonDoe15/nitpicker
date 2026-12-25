//! Whether a version lies in a range of `>=` and `<` bounds, with `||` between ranges.
use super::Answer;

pub type Release = (u64, u64, u64);

fn number(text: &str) -> Option<u64> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
}

/// The three numbers of a full version. A prerelease or build suffix is dropped, so `7.0.0-dev.3` counts as 7.0.0.
pub fn release(version: &str) -> Option<Release> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(number);
    let found = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(found)
}

fn is_within(found: Release, bound: &str) -> bool {
    let limit = |text: &str| release(text).unwrap_or_else(|| panic!("{bound} is not a version bound"));
    match bound.strip_prefix(">=") {
        Some(lowest) => found >= limit(lowest),
        None => found < limit(bound.strip_prefix('<').unwrap_or_default()),
    }
}

pub fn answer(versions: &str, version: Option<&str>) -> Answer {
    let Some(found) = version.and_then(release) else {
        return Answer::Unknown;
    };
    if versions
        .split("||")
        .any(|range| range.split_whitespace().all(|bound| is_within(found, bound)))
    {
        Answer::Holds
    } else {
        Answer::Differs
    }
}
