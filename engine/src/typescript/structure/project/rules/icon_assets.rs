//! `new-icon-asset`: an SVG file of the size of an icon in a project that has an icon package.
use super::super::files::is_non_production;
use crate::project::by_code_units;
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::roots::below_root;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const RULE: &str = "new-icon-asset";
const LARGEST_ICON: f64 = 48.0;
/// How far into a file its `svg` tag may start and end, in UTF-16 units.
const HEAD: usize = 4096;

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<svg(?-u:\b)[^>]*>").expect("a tag"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?|^[+-]?Infinity").expect("a number")
});
static FRAMEWORK_ICON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:favicon|icon|apple-icon)\.svg$").expect("a file name"));
static BRAND_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)logo|brand").expect("a file name"));

/// The attributes that say how large an image is.
struct Attributes {
    view_box: Regex,
    width: Regex,
    height: Regex,
}

static ATTRIBUTES: LazyLock<Attributes> = LazyLock::new(|| {
    let space = r"[\t-\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
    let attribute = |name: &str| {
        Regex::new(&format!(r#"(?i){space}{name}{space}*={space}*["']([^"']*)["']"#)).expect("an attribute")
    };
    Attributes {
        view_box: attribute("viewBox"),
        width: attribute("width"),
        height: attribute("height"),
    }
});

/// The numbers of an attribute as `Number.parseFloat` reads them; what is none is left out.
fn numbers(tag: &str, attribute: &Regex) -> Vec<f64> {
    let Some(found) = attribute.captures(tag) else {
        return Vec::new();
    };
    found[1]
        .split(|character| character == ',' || crate::project::is_js_space(character))
        .filter_map(|part| match NUMBER.find(part)?.as_str() {
            "Infinity" | "+Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            number => number.parse().ok(),
        })
        .collect()
}

fn head(text: &str) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, character)| {
        units += character.len_utf16();
        units > HEAD
    });
    &text[..end.map_or(text.len(), |(at, _)| at)]
}

fn is_icon_sized(text: &str) -> bool {
    let tag = TAG.find(head(text)).map_or("", |tag| tag.as_str());
    let view_box = numbers(tag, &ATTRIBUTES.view_box);
    let sides = if view_box.len() > 2 {
        [view_box.get(2).copied(), view_box.get(3).copied()]
    } else {
        [&ATTRIBUTES.width, &ATTRIBUTES.height].map(|side| numbers(tag, side).first().copied())
    };
    sides.iter().any(Option::is_some) && sides.iter().flatten().all(|side| *side <= LARGEST_ICON)
}

fn may_be_icon(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let is_svg = name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("svg"));
    is_svg && !FRAMEWORK_ICON.is_match(name) && !BRAND_MARK.is_match(name)
}

/// The SVG files under the source roots, without those in a folder that production code has no part in.
fn candidates(project: &Project) -> Vec<&str> {
    let layout = &project.layout;
    let is_skipped = |path: &str| {
        layout.is_excluded(path)
            || layout.is_test_path(path)
            || layout.is_generated_path(path)
            || is_non_production(path)
    };
    let mut folders: HashMap<&str, bool> = HashMap::new();
    let mut found = Vec::new();
    for root in project.existing_roots(&layout.source_roots) {
        for file in project.listed_under(root).iter().filter(|file| may_be_icon(file)) {
            let below = below_root(file, root).map_or(0, |below| file.len() - below.len());
            let mut parents = file[below..].match_indices('/').map(|(at, _)| &file[..below + at]);
            let is_below_skipped = parents.any(|folder| *folders.entry(folder).or_insert_with(|| is_skipped(folder)));
            if !is_below_skipped && !is_skipped(file) {
                found.push(file.as_str());
            }
        }
    }
    found.sort_by(|left, right| by_code_units(left, right));
    found
}

/// `package` is the project's icon package.
pub fn rows(project: &Project, package: &str, exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for file in candidates(project) {
        if exceptions.excepts(RULE, &[file]) || !is_icon_sized(&project.text(file)?) {
            continue;
        }
        let form = format!("Use an icon from {package} instead of adding {file}.");
        let entry = Entry {
            rule: RULE,
            path: file,
            ..Entry::default()
        };
        let message = format!("{form} {}", entry.sentence());
        rows.push(Row::enforceable(RULE, file, RULE, message).allowed_form(form));
    }
    Ok(rows)
}
