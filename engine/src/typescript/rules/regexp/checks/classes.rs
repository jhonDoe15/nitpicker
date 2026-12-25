//! Rules on character classes: no-escape-backspace, no-obscure-range, no-useless-range, no-useless-character-class.
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::run::{Run, mention};
use regex::Regex;
use std::sync::LazyLock;

const BACKSPACE: &str = "regexp/no-escape-backspace";
const OBSCURE: &str = "regexp/no-obscure-range";
const USELESS_RANGE: &str = "regexp/no-useless-range";
const USELESS_CLASS: &str = "regexp/no-useless-character-class";

/// The ranges no-obscure-range allows, from the `regexp/allowed-ranges` setting: `all`, or `low-high` code point
/// pairs joined by `;`; letters and digits without it. `None` for a setting the plugin throws on.
pub fn allowed_ranges(setting: Option<&str>) -> Option<Vec<(u32, u32)>> {
    let Some(setting) = setting else {
        return Some(vec![(0x30, 0x39), (0x41, 0x5a), (0x61, 0x7a)]);
    };
    if setting == "all" {
        return Some(vec![(0, 0x10ffff)]);
    }
    let pair = |range: &str| {
        let (low, high) = range.split_once('-')?;
        Some((low.parse().ok()?, high.parse().ok()?))
    };
    setting.split(';').filter(|range| !range.is_empty()).map(pair).collect()
}

fn escape_kind(raw: &str) -> Option<&'static str> {
    static KINDS: LazyLock<[(Regex, &'static str); 5]> = LazyLock::new(|| {
        [
            (Regex::new(r"^\\[0-7]{1,3}$").expect("octal"), "octal"),
            (Regex::new(r"^\\c[A-Za-z]$").expect("control"), "control"),
            (Regex::new(r"^\\x[0-9A-Fa-f]{2}$").expect("hex"), "hexadecimal"),
            (Regex::new(r"^\\u[0-9A-Fa-f]{4}$").expect("unicode"), "unicode"),
            (
                Regex::new(r"^\\u\{[0-9A-Fa-f]{1,8}\}$").expect("code point"),
                "unicode code point",
            ),
        ]
    });
    if !raw.starts_with('\\') {
        return None;
    }
    KINDS
        .iter()
        .find(|(pattern, _)| pattern.is_match(raw))
        .map(|(_, kind)| *kind)
}

fn is_hex_like(raw: &str) -> bool {
    matches!(escape_kind(raw), Some("hexadecimal" | "unicode" | "unicode code point"))
}

fn code_point(value: u32) -> String {
    format!("U+{value:04x}")
}

pub fn check(run: &mut Run) {
    let allowed = allowed_ranges(run.context.setting("regexp/allowed-ranges")).unwrap_or_default();
    for id in 0..run.pattern.nodes.len() {
        let node = run.pattern.node(id).clone();
        match node.kind {
            Kind::Character if node.value == 8 && run.wants(BACKSPACE) && run.raw(id) == "\\b" => {
                run.report_node(BACKSPACE, id, "Unexpected '[\\b]'. Use '\\u0008' instead.".to_string());
            }
            Kind::CharacterClassRange => {
                let (min, max) = (
                    run.pattern.node(node.children[0]).clone(),
                    run.pattern.node(node.children[1]).clone(),
                );
                if run.wants(OBSCURE) && min.value != max.value {
                    let (low, high) = (run.raw(node.children[0]), run.raw(node.children[1]));
                    let control = escape_kind(&low) == Some("control") && escape_kind(&high) == Some("control");
                    let octal = escape_kind(&low) == Some("octal") && escape_kind(&high) == Some("octal");
                    let hex = (is_hex_like(&low) || min.value == 0) && is_hex_like(&high);
                    let plain = escape_kind(&low).is_none()
                        && escape_kind(&high).is_none()
                        && allowed.iter().any(|(from, to)| *from <= min.value && max.value <= *to);
                    if !(control || octal || hex || plain) {
                        let range = format!(
                            "{} ({} - {})",
                            mention(&run.raw(id)),
                            code_point(min.value),
                            code_point(max.value)
                        );
                        run.report_node(
                            OBSCURE,
                            id,
                            format!("Unexpected obscure character range. The characters of {range} are not obvious."),
                        );
                    }
                }
                if min.value == max.value || min.value + 1 == max.value {
                    run.report_node(
                        USELESS_RANGE,
                        id,
                        "Unexpected unnecessary character ranges. The hyphen is unnecessary.".to_string(),
                    );
                }
            }
            _ => {}
        }
    }
    if run.wants(USELESS_CLASS) {
        useless_classes(run, 0);
    }
}

/// no-useless-character-class, which reports as it leaves each class: inner classes first.
fn useless_classes(run: &mut Run, id: Id) {
    for child in run.pattern.children(id).to_vec() {
        useless_classes(run, child);
    }
    let pattern = run.pattern;
    let node = pattern.node(id);
    if node.kind != Kind::CharacterClass || node.negate {
        return;
    }
    let parent = pattern.parent(id).map(|parent| pattern.node(parent).kind);
    if node.children.len() != 1 && parent == Some(Kind::CharacterClass) {
        run.report_node(
            USELESS_CLASS,
            id,
            "Unexpected unnecessary nesting character class. Can remove brackets.".to_string(),
        );
        return;
    }
    let [element] = node.children.as_slice() else { return };
    let element = *element;
    let raw = run.raw(element);
    if raw == "=" {
        return;
    }
    let inner = pattern.node(element);
    let (kind, additional) = match inner.kind {
        Kind::Character => {
            let numbered = raw.len() > 1
                && raw.starts_with('\\')
                && raw[1..].chars().all(|digit| digit.is_ascii_digit())
                && !raw.starts_with("\\0");
            if raw == "\\b" || numbered || inner.value == u32::from('=') || !unwraps(run, id, &raw) {
                return;
            }
            ("character", "")
        }
        Kind::CharacterClassRange => {
            if pattern.node(inner.children[0]).value != pattern.node(inner.children[1]).value {
                return;
            }
            ("character class range", " and range")
        }
        Kind::ClassStringDisjunction => {
            let classes = pattern.ancestors(id).any(|ancestor| {
                matches!(
                    pattern.node(ancestor).kind,
                    Kind::CharacterClass | Kind::ExpressionCharacterClass
                )
            });
            if !classes {
                return;
            }
            ("string literal", "")
        }
        Kind::CharacterSet(_) => ("character class escape", ""),
        Kind::CharacterClass | Kind::ExpressionCharacterClass => ("character class", ""),
        _ => return,
    };
    run.report_node(
        USELESS_CLASS,
        id,
        format!("Unexpected character class with one {kind}. Can remove brackets{additional}."),
    );
}

/// `canUnwrapped`: whether writing `text` in place of the node leaves the neighbouring text meaning the same.
pub fn unwraps(run: &mut Run, id: Id, text: &str) -> bool {
    let pattern = run.pattern;
    let Some(parent) = pattern.parent(id) else { return true };
    let holder = match pattern.node(parent).kind {
        Kind::Alternative => parent,
        Kind::Quantifier => match pattern.parent(parent) {
            Some(alternative) => alternative,
            None => return true,
        },
        _ => return true,
    };
    let (holder_node, node) = (pattern.node(holder), pattern.node(id));
    let (holder_start, holder_end, start, end) = (holder_node.start, holder_node.end, node.start, node.end);
    let before = run.text(holder_start, start);
    let after = run.text(end, holder_end);
    !super::sets::might_create_new_element(&before, text) && !super::sets::might_create_new_element(text, &after)
}
