//! How often a `@Scheduled` method fires, in seconds.
use super::settings::Settings;
use crate::java::types::project::JavaProject;
use regex::Regex;
use std::sync::LazyLock;

static SIMPLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\s*(ms|s|m|h|d)$").expect("pattern"));
static ISO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^P(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)(?:\.\d+)?S)?)?$").expect("pattern")
});
static UNIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"timeUnit\s*=\s*[\w.]*?([A-Z]+)\b").expect("pattern"));
static EVERY_MINUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:\*|\d+|\*/\d+|\d+/\d+)\s+(?:\*|\*/1|0/1)(?:\s+[*?]){4}\s*$").expect("pattern")
});

static ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b(\w+)\s*=\s*("[^"]*"|[^,")]+)"#).expect("pattern"));

const MINUTE: f64 = 60.0;
/// A first run later than this may come after the test is over.
const SOON: f64 = 10.0;

fn unit_seconds(annotation: &str) -> Option<f64> {
    let Some(unit) = UNIT.captures(annotation) else {
        return Some(0.001);
    };
    Some(match &unit[1] {
        "NANOSECONDS" => 1e-9,
        "MICROSECONDS" => 1e-6,
        "MILLISECONDS" => 0.001,
        "SECONDS" => 1.0,
        "MINUTES" => MINUTE,
        "HOURS" => 3600.0,
        "DAYS" => 86400.0,
        _ => return None,
    })
}

fn duration(text: &str, unit: f64) -> Option<f64> {
    let text = text.trim();
    if let Ok(count) = text.parse::<u64>() {
        return Some(count as f64 * unit);
    }
    if let Some(parts) = SIMPLE.captures(text) {
        let scale = [("ms", 0.001), ("s", 1.0), ("m", MINUTE), ("h", 3600.0), ("d", 86400.0)];
        let scale = scale.iter().find(|(name, _)| *name == &parts[2])?.1;
        return Some(parts[1].parse::<f64>().ok()? * scale);
    }
    let parts = ISO.captures(text)?;
    let part = |index: usize| parts.get(index).and_then(|part| part.as_str().parse::<f64>().ok());
    let scales = [(1, 86400.0), (2, 3600.0), (3, MINUTE), (4, 1.0)];
    let counted: Vec<f64> = scales
        .iter()
        .filter_map(|(index, scale)| Some(part(*index)? * scale))
        .collect();
    (!counted.is_empty()).then(|| counted.iter().sum())
}

/// The value of a constant that a class of the project declares, or that is written without its class.
fn constant(project: &JavaProject, written: &str) -> Option<f64> {
    let (owner, name) = written.rsplit_once('.').unwrap_or(("", written));
    let ending = format!(".{}", owner.rsplit('.').next().unwrap_or_default());
    let known = owner.is_empty()
        || project
            .sources
            .keys()
            .any(|class| class.ends_with(&ending) || class == owner);
    project
        .numbers
        .get(name)
        .copied()
        .flatten()
        .filter(|_| known)
        .map(|value| value as f64)
}

/// The value of `1000`, `10_000L`, `30 * 60 * 1000` or a constant of the project.
fn number(project: &JavaProject, text: &str) -> Option<f64> {
    let factor = |part: &str| {
        let digits = part.trim().trim_end_matches(['l', 'L']).replace('_', "");
        digits.parse::<f64>().ok().or_else(|| constant(project, part.trim()))
    };
    text.split('*').map(factor).product()
}

/// The value of one attribute of an annotation, up to the comma or bracket that ends it.
fn attribute<'a>(annotation: &'a str, name: &str) -> Option<&'a str> {
    let mut written = ATTRIBUTE.captures_iter(annotation);
    written
        .find(|found| &found[1] == name)
        .and_then(|found| found.get(2))
        .map(|value| value.as_str().trim())
}

/// The longest time an attribute may give: `None` when it is not known, `Some(None)` when it is not written.
fn longest(project: &JavaProject, settings: &Settings, annotation: &str, name: &str) -> Option<Option<f64>> {
    let unit = unit_seconds(annotation)?;
    if let Some(written) = attribute(annotation, name) {
        return number(project, written).map(|count| Some(count * unit));
    }
    let Some(written) = attribute(annotation, &format!("{name}String")) else {
        return Some(None);
    };
    let text = written.strip_prefix('"')?.strip_suffix('"')?;
    let values: Option<Vec<f64>> = settings
        .resolve(text)?
        .iter()
        .map(|value| duration(value, unit))
        .collect();
    values.map(|values| values.into_iter().reduce(f64::max))
}

/// The seconds between two runs when the job surely fires at the start, and again every minute or sooner.
pub fn fires_every(project: &JavaProject, settings: &Settings, annotation: &str) -> Option<f64> {
    if let Some(cron) = attribute(annotation, "cron") {
        let text = cron.strip_prefix('"')?.strip_suffix('"')?;
        return settings
            .resolve(text)?
            .iter()
            .all(|cron| EVERY_MINUTE.is_match(cron))
            .then_some(MINUTE);
    }
    let first = longest(project, settings, annotation, "initialDelay")?.unwrap_or_default();
    let delay = longest(project, settings, annotation, "fixedDelay")?;
    let period = delay.or(longest(project, settings, annotation, "fixedRate")?)?;
    (first <= SOON && period <= MINUTE).then_some(period)
}

#[cfg(test)]
mod tests {
    use super::{Settings, fires_every};
    use crate::java::types::project::JavaProject;

    #[test]
    fn only_a_timer_that_surely_fires_each_minute_counts() {
        let project = JavaProject::default();
        let every = |text: &str| fires_every(&project, &Settings::default(), text);
        assert_eq!(every("@Scheduled(fixedDelay = 5000)"), Some(5.0));
        assert_eq!(every("@Scheduled(fixedRate = 2 * 10_000L)"), Some(20.0));
        assert_eq!(
            every("@Scheduled(fixedRate = 20, timeUnit = TimeUnit.SECONDS)"),
            Some(20.0)
        );
        assert_eq!(
            every("@Scheduled(fixedDelayString = \"${relay.every:PT5S}\")"),
            Some(5.0)
        );
        assert_eq!(
            every("@Scheduled(fixedDelayString = \"500ms\", initialDelayString = \"1s\")"),
            Some(0.5)
        );
        assert_eq!(every("@Scheduled(cron = \"0 * * * * *\")"), Some(60.0));
        for slow in [
            "@Scheduled(fixedDelay = 5, timeUnit = TimeUnit.MINUTES)",
            "@Scheduled(fixedDelay = 5000, initialDelay = 3_600_000)",
            "@Scheduled(fixedDelayString = \"${relay.every}\")",
            "@Scheduled(fixedDelay = UNKNOWN)",
            "@Scheduled(fixedDelay = 5000, initialDelay = 60_000)",
            "@Scheduled(cron = \"0 0 3 * * *\")",
            "@Scheduled(cron = \"-\")",
        ] {
            assert_eq!(every(slow), None, "{slow}");
        }
    }
}
