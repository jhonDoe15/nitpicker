use super::sources::Source;
use serde_json::Value;
use std::path::Path;

pub fn hosted(folder: &Path) -> Option<Vec<Source>> {
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).ok();
    let mut found = Vec::new();
    if folder.join("vercel.ts").is_file() {
        return None;
    }
    if let Some(text) = read("vercel.json") {
        let settings: Value = serde_json::from_str(&text).ok()?;
        if settings.get("routes").is_some() {
            return None;
        }
        for section in ["rewrites", "redirects"] {
            for rule in settings.get(section).and_then(Value::as_array).into_iter().flatten() {
                found.push(Source::of(rule.get("source")?.as_str()?)?);
            }
        }
    }
    if let Some(text) = read("netlify.toml") {
        let settings: toml::Table = toml::from_str(&text).ok()?;
        for rule in settings
            .get("redirects")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            found.push(Source::of(rule.get("from")?.as_str()?)?);
        }
    }
    for name in ["_redirects", "public/_redirects"] {
        let text = read(name).unwrap_or_default();
        let lines = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        for line in lines {
            found.push(Source::of(line.split_whitespace().next()?)?);
        }
    }
    Some(found)
}
