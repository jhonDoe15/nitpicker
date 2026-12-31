//! One module kept once per supported version: reported once, and an older twin of a reported pair not at all.
use super::{Match, Report, Side, list_names};
use crate::near::tree::compare_text;
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use regex::Regex;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+(?:[._][0-9]+)*$").expect("pattern"));
static VERSIONS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+(?:[._][0-9]+)*/").expect("pattern"));
static VERSION_LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[-_.])v$").expect("pattern"));
const EXAMPLES: usize = 2;

static BY_VERSION: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut preferences = CollatorPreferences::default();
    preferences.numeric_ordering = Some(CollationNumericOrdering::True);
    Collator::try_new(preferences, Default::default()).expect("the root collation is built in")
});

fn by_version(left: &str, right: &str) -> Ordering {
    BY_VERSION.compare(left, right)
}

struct Place<'f> {
    stem: &'f str,
    left: &'f str,
    right: &'f str,
    holds_module: bool,
}

fn versions_of<'f>(left: &'f str, right: &'f str, holds_module: bool) -> Option<Place<'f>> {
    let stem_end = VERSION.find(left).map_or(left.len(), |found| found.start());
    let stem = &left[..stem_end];
    let other_end = VERSION.find(right).map_or(right.len(), |found| found.start());
    (stem != left && stem != right && stem == &right[..other_end]).then(|| Place {
        stem,
        left: &left[stem_end..],
        right: &right[stem_end..],
        holds_module,
    })
}

fn is_version(place: &Place) -> bool {
    VERSION_LETTER.is_match(place.stem)
        || [place.left, place.right]
            .iter()
            .any(|version| version.contains(['.', '_']))
        || (!place.stem.is_empty() && place.holds_module)
}

pub(super) fn is_other_version([here, other]: [Side; 2]) -> bool {
    let left: Vec<&str> = here.unit.file.split('/').collect();
    let right: Vec<&str> = other.unit.file.split('/').collect();
    if left.len() != right.len() || left.last() != right.last() {
        return false;
    }
    let source = left.iter().rposition(|folder| *folder == "src");
    let mut places = Vec::new();
    for (index, (folder, twin)) in left.iter().zip(&right).enumerate() {
        if folder == twin {
            continue;
        }
        let holds_module = source.is_some_and(|source| index < source);
        let Some(place) = versions_of(folder, twin, holds_module) else {
            return false;
        };
        places.push(place);
    }
    let digits: HashSet<String> = places
        .iter()
        .map(|place| format!("{}|{}", place.left, place.right).replace(['.', '_'], ""))
        .collect();
    places.iter().any(is_version) && digits.len() == 1
}

fn module_of(file: &str, other: &str) -> (String, String) {
    let folders: Vec<&str> = file.split('/').collect();
    let others: Vec<&str> = other.split('/').collect();
    let place = (0..folders.len())
        .find(|at| others.get(*at) != Some(&folders[*at]))
        .unwrap_or(folders.len() - 1);
    let mut module = folders[..place].to_vec();
    module.push(folders[place]);
    let family = VERSION.replace(folders[place], "*");
    let mut grouped = folders[..place].to_vec();
    grouped.push(&family);
    (module.join("/"), grouped.join("/"))
}

struct Twin<'m, 'u> {
    module: String,
    unit: &'m Side<'u>,
}

fn family_report(family: &str, twins: &[Twin]) -> Report {
    let mut modules: Vec<&str> = Vec::new();
    for twin in twins {
        if !modules.contains(&twin.module.as_str()) {
            modules.push(&twin.module);
        }
    }
    modules.sort_by(|left, right| by_version(left, right));
    let newest = modules.last().copied().unwrap_or("");
    let mut copies: Vec<&Twin> = twins.iter().filter(|twin| twin.module == newest).collect();
    copies.sort_by(|left, right| {
        let (one, other) = (left.unit.unit, right.unit.unit);
        compare_text(&one.name, &other.name).then(one.start.cmp(&other.start))
    });
    let mut names: Vec<String> = Vec::new();
    for copy in &copies {
        if !names.contains(&copy.unit.unit.name) {
            names.push(copy.unit.unit.name.clone());
        }
    }
    let unit = copies[0].unit.unit;
    let count = match names.len() {
        1 => "1 function".to_owned(),
        several => format!("{several} functions"),
    };
    let users = match modules.len() {
        2 => "both".to_owned(),
        several => format!("all {several}"),
    };
    let older: Vec<String> = modules[..modules.len() - 1]
        .iter()
        .map(|module| (*module).to_owned())
        .collect();
    names.truncate(EXAMPLES);
    Report {
        path: unit.file.clone(),
        identity: format!("near-duplicate:{family}#versions"),
        symbol: unit.name.clone(),
        line: unit.start,
        name: newest.to_owned(),
        other: list_names(&older),
        difference: format!("in {count}, such as {}", list_names(&names)),
        fix: format!("Move what they share into one module that {users} use, and keep only the differences in each."),
    }
}

pub(super) fn module_reports(matches: &[&Match]) -> Vec<Report> {
    let mut families: BTreeMap<Vec<u16>, (String, Vec<Twin>)> = BTreeMap::new();
    for found in matches {
        let [here, other] = &found.pair;
        for (unit, twin) in [(here, other), (other, here)] {
            let (module, family) = module_of(&unit.unit.file, &twin.unit.file);
            let key = crate::near::text::utf16(&family);
            let entry = families.entry(key).or_insert_with(|| (family, Vec::new()));
            entry.1.push(Twin { module, unit });
        }
    }
    families
        .values()
        .map(|(family, twins)| family_report(family, twins))
        .collect()
}

fn place_of(side: Side) -> String {
    format!("{}#{}", VERSIONS.replace_all(&side.unit.file, "*/"), side.unit.name)
}

fn places_of(found: &Match) -> [String; 2] {
    let mut places = found.pair.map(place_of);
    places.sort_by(|left, right| compare_text(left, right));
    places
}

fn is_newer_twin(unit: Side, twin: Side) -> bool {
    place_of(unit) == place_of(twin)
        && is_other_version([unit, twin])
        && by_version(&unit.unit.file, &twin.unit.file).is_lt()
}

fn is_repeated_by(older: [Side; 2], newer: [Side; 2], is_whole: &mut impl FnMut(&str, &str) -> bool) -> bool {
    let twins: Vec<(Side, Side)> = older
        .into_iter()
        .zip(newer)
        .filter(|(unit, twin)| unit.unit.id != twin.unit.id)
        .collect();
    !twins.is_empty()
        && twins.iter().all(|(unit, twin)| is_newer_twin(*unit, *twin))
        && twins.iter().all(|(unit, twin)| is_whole(&unit.unit.id, &twin.unit.id))
}

pub(super) fn without_older<'u>(
    matches: Vec<Match<'u>>,
    mut is_whole: impl FnMut(&str, &str) -> bool,
) -> Vec<Match<'u>> {
    let mut by_places: HashMap<[String; 2], Vec<[Side; 2]>> = HashMap::new();
    for found in &matches {
        by_places.entry(places_of(found)).or_default().push(found.pair);
    }
    let repeated: Vec<bool> = matches
        .iter()
        .map(|found| {
            by_places[&places_of(found)].iter().any(|[here, other]| {
                is_repeated_by(found.pair, [*here, *other], &mut is_whole)
                    || is_repeated_by(found.pair, [*other, *here], &mut is_whole)
            })
        })
        .collect();
    matches
        .into_iter()
        .zip(repeated)
        .filter_map(|(found, repeated)| (!repeated).then_some(found))
        .collect()
}
