use super::{Property, is_letter_or_number};
use regex::Regex;
use std::collections::BTreeSet;
use std::fmt::Write as _;

fn runs(codes: &BTreeSet<u32>) -> String {
    let mut found: Vec<(u32, u32)> = Vec::new();
    for &code in codes {
        match found.last_mut() {
            Some(last) if last.1 + 1 == code => last.1 = code,
            _ => found.push((code, code)),
        }
    }
    found
        .iter()
        .map(|(low, high)| format!("{low:x}-{high:x}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn codes(text: &str) -> BTreeSet<u32> {
    super::ranges(text)
        .into_iter()
        .flat_map(|(low, high)| low..=high)
        .filter(|code| char::from_u32(*code).is_some())
        .collect()
}

#[test]
#[ignore = "regenerates properties.tsv from NITPICKER_NODE_UNICODE_SETS"]
fn write_properties() {
    let path = std::env::var("NITPICKER_NODE_UNICODE_SETS").expect("NITPICKER_NODE_UNICODE_SETS");
    let text = std::fs::read_to_string(path).expect("node sets");
    let mut spellings = Vec::new();
    let mut overlays = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["=", spelling, key] => spellings.push((*spelling, *key)),
            [key, node] => {
                let node = codes(node);
                let Ok(pattern) = Regex::new(&format!(r"^\p{{{key}}}$")) else {
                    overlays.push((*key, "whole", runs(&node)));
                    continue;
                };
                let crate_set: BTreeSet<u32> = (0..=0x10FFFF_u32)
                    .filter_map(char::from_u32)
                    .filter(|character| pattern.is_match(character.encode_utf8(&mut [0; 4])))
                    .map(|character| character as u32)
                    .collect();
                let flips: BTreeSet<u32> = node.symmetric_difference(&crate_set).copied().collect();
                if !flips.is_empty() {
                    overlays.push((*key, "flip", runs(&flips)));
                }
            }
            _ => {}
        }
    }
    let kept: BTreeSet<&str> = overlays.iter().map(|(key, _, _)| *key).collect();
    let mut out = String::new();
    for (spelling, key) in spellings.iter().filter(|(_, key)| kept.contains(key)) {
        let _ = writeln!(out, "=\t{spelling}\t{key}");
    }
    for (key, kind, ranges) in &overlays {
        let _ = writeln!(out, "{key}\t{kind}\t{ranges}");
    }
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/src/typescript/unicode/properties.tsv"),
        out,
    )
    .expect("write");
}

#[test]
fn letters_and_numbers_added_in_recent_unicode_versions_count() {
    for code in [
        0x088F, 0x0C5C, 0x0CDC, 0xA7CE, 0xA7CF, 0x10940, 0x10959, 0x11DB0, 0x11DDB, 0x16EA0, 0x16EB8,
    ] {
        assert!(is_letter_or_number(char::from_u32(code).expect("scalar")), "{code:x}");
    }
    assert!(!is_letter_or_number('-'));
    assert!(is_letter_or_number('a') && is_letter_or_number('7'));
}

#[test]
fn spellings_name_one_property() {
    let latin = |spelling: &str| Property::named(spelling).expect(spelling);
    for spelling in ["Script=Latin", "sc=Latn", "Script_Extensions=Latin", "scx=Latn"] {
        assert!(latin(spelling).contains('a'), "{spelling}");
    }
    for spelling in ["Letter", "gc=L", "General_Category=Letter", "Alpha", "Alphabetic"] {
        assert!(latin(spelling).contains('\u{A7CE}'), "{spelling}");
    }
    assert!(latin("Lo").contains('\u{0295}') && !latin("Ll").contains('\u{0295}'));
    assert!(latin("Assigned").contains('\u{088F}') && !latin("Cn").contains('\u{088F}'));
    assert!(Property::named("No_Such_Property").is_none());
}

#[test]
fn regex_properties_answer_as_node_does_on_recent_characters() {
    let units = |pattern: &str, units: &[u16]| {
        crate::typescript::js_regex::JsRegex::new(pattern, "u")
            .expect(pattern)
            .test(units)
    };
    let test = |pattern: &str, text: &str| units(pattern, &text.encode_utf16().collect::<Vec<u16>>());
    assert_eq!(test(r"^\p{sc=Sidetic}$", "\u{10940}"), Some(true));
    assert_eq!(test(r"^\p{Script=Unknown}$", "\u{0378}"), Some(true));
    assert_eq!(test(r"^\p{Lu}\p{Ll}$", "\u{A7CE}\u{A7CF}"), Some(true));
    assert_eq!(test(r"^\P{Assigned}$", "\u{088F}"), Some(false));
    assert_eq!(units(r"^\p{Cs}$", &[0xD800]), Some(true));
}
