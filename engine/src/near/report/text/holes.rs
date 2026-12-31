//! The differing values of a message, each written so that the two sides read apart.
use super::list_names;
use crate::near::findings::Hole;
use crate::near::text::{from_utf16, utf16};
use crate::near::tree::Node;
use regex::Regex;
use std::sync::LazyLock;

const SHOWN_TEXT: usize = 40;
const SHOWN_BEFORE: usize = 12;
const ELLIPSIS: &str = "...";

static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s\u{feff}--\u{85}]+").expect("pattern"));
static PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+:").expect("pattern"));
static TYPE_HOME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\**)[A-Za-z0-9_./~-]+#([A-Za-z0-9_]+)$").expect("pattern"));

fn short_text(text: &str, limit: usize) -> String {
    let flat = SPACE.replace_all(text, " ");
    let units = utf16(&flat);
    if units.len() > limit {
        format!("{}{ELLIPSIS}", from_utf16(&units[..limit - ELLIPSIS.len()]))
    } else {
        flat.into_owned()
    }
}

fn value_text(node: &Node) -> &str {
    node.value.as_deref().unwrap_or("")
}

fn without_shared_prefix(value: &str, other: &str) -> String {
    let own = PREFIX.replace(value, "");
    let theirs = utf16(&PREFIX.replace(other, ""));
    let shared = own
        .chars()
        .enumerate()
        .position(|(index, character)| theirs.get(index).map(|unit| u32::from(*unit)) != Some(character as u32));
    let units = utf16(&own);
    let head = &units[..shared.unwrap_or(units.len()).min(units.len())];
    let cut = head
        .iter()
        .rposition(|unit| *unit == u16::from(b'.') || *unit == u16::from(b'/'))
        .map_or(0, |at| at + 1);
    from_utf16(&units[cut..])
}

fn place_of(node: &Node) -> String {
    match node.start {
        None => format!("the {}", node.kind),
        Some(start) => format!("the {} on line {start}", node.kind),
    }
}

fn hole_text(node: &Node, other: &Node) -> String {
    match &*node.kind {
        "none" => "nothing".to_owned(),
        "literal" => short_text(value_text(node), SHOWN_TEXT),
        "type" => short_text(&TYPE_HOME.replace(value_text(node), "${1}${2}"), SHOWN_TEXT),
        "name" if node.text == other.text => without_shared_prefix(value_text(node), value_text(other)),
        _ => node
            .text
            .as_deref()
            .map_or_else(|| place_of(node), |text| short_text(text, SHOWN_TEXT)),
    }
}

fn text_from_difference(node: &Node, other: &Node) -> String {
    let own: Vec<char> = value_text(node).chars().collect();
    let theirs: Vec<char> = value_text(other).chars().collect();
    let first = (0..own.len()).find(|at| theirs.get(*at) != Some(&own[*at]));
    let start = first.unwrap_or(own.len()).saturating_sub(SHOWN_BEFORE);
    let rest: String = own[start..].iter().collect();
    format!("{ELLIPSIS}{}", short_text(&rest, SHOWN_TEXT))
}

fn hole_texts(here: &Node, there: &Node) -> String {
    let (own, other) = (hole_text(here, there), hole_text(there, here));
    if own != other {
        return format!("{own} / {other}");
    }
    let cut = (text_from_difference(here, there), text_from_difference(there, here));
    if cut.0 == cut.1 {
        format!("{} / {}", place_of(here), place_of(there))
    } else {
        format!("{} / {}", cut.0, cut.1)
    }
}

pub(super) fn hole_list(parameters: &[Hole]) -> String {
    let texts: Vec<String> = parameters
        .iter()
        .map(|hole| hole_texts(&hole.right, &hole.left))
        .collect();
    list_names(&texts)
}
