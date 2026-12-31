//! Functions that are apart by design: tests, platform variants, example programs and translations.
use super::Match;
use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

static EXAMPLE_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)^(?:examples?|samples|demos?|quickstarts?|tutorials?|",
        r".+-(?:examples?|samples?|demos?|quickstarts?|tutorials?))$"
    ))
});
static BENCHMARK_FOLDER: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(?:.+-)?(?:benchmarks?|microbench|jmh)$"));
static EXAMPLE_PACKAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:examples|samples)$"));
static JVM_ROOT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^((?:.*/)?src/[^/]+/(?:java|kotlin|scala|groovy))/"));
static PLATFORM_SOURCE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:.*/)?src/([A-Za-z0-9]+)Main/(?:kotlin|java)/(.+)$"));
static LOCALE_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:^|/)(?:locales?|i18n|l10n|langs?|nls|translations?)/"));
static LOCALE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^[a-z]{2,3}(?:[-_](?:[a-z]{2}|[a-z]{4}|[0-9]{3})){0,2}$"));
static EXTENSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.[A-Za-z0-9_]+$"));

fn example_program(file: &str) -> Option<String> {
    let parts: Vec<&str> = file.split('/').collect();
    let folders = &parts[..parts.len() - 1];
    let above: Vec<&str> = match JVM_ROOT.captures(file) {
        Some(root) => root.get(1).expect("group").as_str().split('/').collect(),
        None => folders.to_vec(),
    };
    let last = |folders: &[&str], wanted: &Regex| folders.iter().rposition(|folder| wanted.is_match(folder));
    if last(&above, &BENCHMARK_FOLDER).is_some() {
        return Some(file.to_owned());
    }
    let place = last(&above, &EXAMPLE_FOLDER).or_else(|| last(folders, &EXAMPLE_PACKAGE))?;
    let plural = parts[place].to_lowercase().ends_with('s');
    let depth = if plural { 2 } else { 1 };
    Some(parts[..(place + depth).min(parts.len())].join("/"))
}

fn is_platform_variant(found: &Match) -> bool {
    let [Some(left), Some(right)] = found.pair.map(|side| {
        let groups = PLATFORM_SOURCE.captures(&side.unit.file)?;
        let group = |at| groups.get(at).expect("group").as_str();
        Some((group(1), group(2), side.unit.name.as_str()))
    }) else {
        return false;
    };
    left.0 != right.0 && (left.1 == right.1 || left.2 == right.2)
}

fn are_translations(found: &Match) -> bool {
    let is_string = |node: &crate::near::tree::Node| node.is("literal") && node.literal.as_deref() == Some("string");
    let [here, other] = found.pair.map(|side| side.unit.file.as_str());
    if found.finding.verdict != "parameterizable" || ![here, other].iter().all(|file| LOCALE_FOLDER.is_match(file)) {
        return false;
    }
    let (left, right) = (EXTENSION.replace(here, ""), EXTENSION.replace(other, ""));
    let (left, right): (Vec<&str>, Vec<&str>) = (left.split('/').collect(), right.split('/').collect());
    let own: Vec<&&str> = left
        .iter()
        .enumerate()
        .filter(|(at, part)| right.get(*at) != Some(*part))
        .map(|(_, part)| part)
        .collect();
    let others = right
        .iter()
        .enumerate()
        .filter(|(at, part)| left.get(*at) != Some(*part))
        .map(|(_, part)| part);
    left.len() == right.len()
        && !own.is_empty()
        && own.iter().copied().chain(others).all(|part| LOCALE.is_match(part))
        && found
            .finding
            .parameters
            .iter()
            .all(|hole| is_string(&hole.left) && is_string(&hole.right))
}

pub(super) fn is_kept_apart(found: &Match) -> bool {
    if found.pair.iter().all(|side| side.unit.test) || is_platform_variant(found) {
        return true;
    }
    let [left, right] = found.pair.map(|side| example_program(&side.unit.file));
    let examples = left.is_some() && right.is_some() && left != right;
    examples || are_translations(found)
}
