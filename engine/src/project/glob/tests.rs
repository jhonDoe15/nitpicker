//! The cases that `shared/paths/glob.mts` answers too. They hold every short glob over the characters that could mean
//! something, so a glob feature that only one side has fails here or there.
use super::{Globs, js_source};
use crate::project::by_code_units;
use rayon::prelude::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Deserialize)]
struct Case {
    glob: String,
    source: String,
    matching: Vec<String>,
    other: Vec<String>,
}

#[derive(Deserialize)]
struct Unclosed {
    glob: String,
    source: String,
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Short {
    characters: String,
    longest: u32,
    paths: Vec<String>,
    digests: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Cases {
    globs: Vec<Case>,
    unclosed: Vec<Unclosed>,
    short: Short,
    sorted: Vec<String>,
}

fn cases() -> Cases {
    serde_json::from_str(include_str!("../../../../shared/paths/glob-cases.json")).expect("glob cases")
}

fn matcher(glob: &str) -> Result<Globs, String> {
    Globs::new(&[glob])
}

#[test]
fn matches_what_the_typescript_matches() {
    for Case {
        glob,
        source,
        matching,
        other,
    } in cases().globs
    {
        let globs = matcher(&glob).expect("a glob");
        assert_eq!(js_source(&glob), source);
        assert!(
            matching.iter().all(|path| globs.is_match(path)),
            "{glob} matches {matching:?}"
        );
        assert!(
            !other.iter().any(|path| globs.is_match(path)),
            "{glob} leaves out {other:?}"
        );
    }
}

#[test]
fn refuses_a_brace_that_is_never_closed() {
    for Unclosed { glob, source, message } in cases().unclosed {
        assert_eq!(matcher(&glob).expect_err("an invalid glob"), message);
        assert_eq!(js_source(&glob), source);
    }
}

fn answer(glob: &str, paths: &[String]) -> String {
    let Ok(globs) = matcher(glob) else {
        return format!("{glob}\tinvalid\n");
    };
    let bits: String = paths
        .iter()
        .map(|path| if globs.is_match(path) { '1' } else { '0' })
        .collect();
    format!("{glob}\t{bits}\t{}\n", js_source(glob))
}

fn longer(globs: &[String], characters: &str) -> Vec<String> {
    globs
        .iter()
        .flat_map(|glob| characters.chars().map(move |character| format!("{glob}{character}")))
        .collect()
}

#[test]
fn reads_every_short_glob_as_the_typescript_does() {
    let Short {
        characters,
        longest,
        paths,
        digests,
    } = cases().short;
    let first: Vec<char> = characters.chars().collect();
    let digest_of = |first: char| {
        let mut globs = vec![first.to_string()];
        let mut answers = String::new();
        for _ in 0..longest {
            answers.extend(globs.iter().map(|glob| answer(glob, &paths)));
            globs = longer(&globs, &characters);
        }
        let mut digest = String::new();
        for byte in Sha256::digest(answers).iter().take(8) {
            write!(digest, "{byte:02x}").expect("text");
        }
        (first.to_string(), digest)
    };
    let found: BTreeMap<_, _> = first.into_par_iter().map(digest_of).collect();
    assert_eq!(found, digests);
}

#[test]
fn asks_globs_together_as_one_by_one() {
    let globs = Globs::new(&["src/**/*.ts", "{a,b}/x", "docs/**"]).expect("globs");
    let matched = ["src/a/b.ts", "b/x", "docs/a", "a/y", "xdocs/a"].map(|path| globs.is_match(path));
    assert_eq!(matched, [true, true, true, false, false]);
    assert!(!Globs::new::<&str>(&[]).expect("no globs").is_match(""));
}

#[test]
fn sorts_by_code_units() {
    let sorted = cases().sorted;
    let mut again: Vec<String> = sorted.iter().rev().cloned().collect();
    again.sort_by(|left, right| by_code_units(left, right));
    assert_eq!(again, sorted);
}
