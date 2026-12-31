//! The hash of a whole file that stays the same when the file or what it imports moves.
use crate::project::identity::hash;
use crate::typescript::knip::files::paths::{dirname, join};
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// The content between the quotes holds no quote, so that the closing one is always the next.
static SPECIFIER: LazyLock<Regex> = LazyLock::new(|| {
    let space = r"[[\s\x{FEFF}]--\x{85}]*";
    let path = r#"\.{1,2}(?:/[^'"`\r\n]*)?"#;
    let lead = format!(r"(?-u:\b)(?:from{space}|import{space}(?:\({space})?|require{space}\({space})");
    Regex::new(&format!(r#"({lead})(?:'({path})'|"({path})"|`({path})`)"#)).expect("a relative module name")
});
static STEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\.d)?\.[cm]?[jt]sx?$|/index(?:\.[cm]?[jt]sx?)?$").expect("the end of a script's name")
});

fn without_relative_names(text: &str, file: &str) -> String {
    let folder = dirname(file);
    let stemmed = |found: &Captures| {
        let (index, name) = (2..=4)
            .find_map(|group| found.get(group).map(|name| (group, name.as_str())))
            .expect("one of the quotes");
        let quote = ['\'', '"', '`'][index - 2];
        let target = join(&folder, name);
        format!("{}{quote}{}{quote}", &found[1], STEM.replace(&target, ""))
    };
    SPECIFIER.replace_all(text, stemmed).into_owned()
}

pub fn whole_file_hash(text: &str, file: &str) -> String {
    hash(&without_relative_names(text, file))
}
