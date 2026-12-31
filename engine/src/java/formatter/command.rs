//! `java-format --files <list> --out <file> --left <file> [--aosp | --palantir]
//! [--formatter-version <version>] [--formatter-jdk <n>] [--skip-javadoc-formatting] [--skip-reflowing-long-strings]
//! [--replace]`: the files that google-java-format, or with `--palantir` palantir-java-format, would write in another
//! way, one path a line, as its `--dry-run` prints them. `--formatter-version` picks what palantir-java-format changed
//! between releases, and is refused when it is none that this formatter knows. `--left` gets the files that this formatter does not
//! read, for the original to judge. With `--replace` the files are written as well.
use super::{Options, Release, formatted};
use crate::cli::args::{self, Args};
use crate::engine::guard;
use rayon::prelude::*;
use std::ops::RangeInclusive;

const PASS: &str = "java-format";
/// The first JDK that reads `///` comments as Javadoc.
const MARKDOWN_JDK: u32 = 23;
/// The releases that this formatter writes like.
const GOOGLE: RangeInclusive<Release> = (1, 28)..=(1, 35);
const PALANTIR: RangeInclusive<Release> = (2, 89)..=(2, 103);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Formatted,
    Unformatted,
    Left,
}

fn verdict(file: &str, options: Options, replaces: bool) -> Option<Verdict> {
    let text = std::fs::read_to_string(file).ok()?;
    let output = formatted(&text, options)?;
    if output == text {
        return Some(Verdict::Formatted);
    }
    if replaces {
        std::fs::write(file, output).ok()?;
    }
    Some(Verdict::Unformatted)
}

/// The release of a version such as `2.90.0`, when it is one that this formatter knows.
fn known_release(version: &str, is_palantir: bool) -> Option<Release> {
    let (major, rest) = version.split_once('.')?;
    let (minor, patch) = rest.split_once('.')?;
    patch.parse::<u32>().ok()?;
    let release = (major.parse().ok()?, minor.parse().ok()?);
    let known = if is_palantir { PALANTIR } else { GOOGLE };
    known.contains(&release).then_some(release)
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(PASS, rest);
    let (mut list, mut out, mut left, mut version) = (None, None, None, None);
    let mut options = Options::default();
    let mut replaces = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            "--left" => left = Some(arguments.value("--left")),
            "--formatter-jdk" => options.has_markdown = arguments.number::<u32>("--formatter-jdk") >= MARKDOWN_JDK,
            "--formatter-version" => version = Some(arguments.value("--formatter-version")),
            "--aosp" => options.unit = 2,
            "--palantir" => options = options.for_palantir(),
            "--skip-javadoc-formatting" => options.javadoc = false,
            "--skip-reflowing-long-strings" => options.reflows = false,
            "--replace" => replaces = true,
            other => arguments.unknown(other),
        }
    }
    if let Some(version) = version {
        options.release = known_release(&version, options.is_palantir)
            .unwrap_or_else(|| args::fail(&format!("{PASS}: does not format like version {version}")));
    }
    let files = args::lines(&arguments.required(list, "--files"));
    let (out, left) = (arguments.required(out, "--out"), arguments.required(left, "--left"));
    let judged = |file: &String| {
        let found = guard::file(PASS, file, || verdict(file, options, replaces));
        found.ok().flatten().unwrap_or(Verdict::Left)
    };
    let verdicts: Vec<Verdict> = files.par_iter().map(judged).collect();
    let with = |wanted: Verdict| {
        let chosen = files.iter().zip(&verdicts).filter(|(_, verdict)| **verdict == wanted);
        chosen.map(|(file, _)| format!("{file}\n")).collect::<String>()
    };
    args::emit(Some(&out), &with(Verdict::Unformatted));
    args::emit(Some(&left), &with(Verdict::Left));
}
