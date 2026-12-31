//! `java-format --files <list> --out <file> --left <file> [--aosp] [--formatter-jdk <n>] [--skip-javadoc-formatting]
//! [--skip-reflowing-long-strings] [--replace]`: the files that google-java-format would write in another way, one path
//! a line, as its `--dry-run` prints them. `--left` gets the files that this formatter does not read, for the original
//! to judge. With `--replace` the files are written as well.
use super::{Options, formatted};
use crate::cli::args::{self, Args};
use crate::engine::guard;
use rayon::prelude::*;

const PASS: &str = "java-format";
const WIDTH: usize = 100;
/// The first JDK that reads `///` comments as Javadoc.
const MARKDOWN_JDK: u32 = 23;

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

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(PASS, rest);
    let (mut list, mut out, mut left) = (None, None, None);
    let mut options = Options {
        unit: 1,
        width: WIDTH,
        javadoc: true,
        reflows: true,
        has_markdown: true,
    };
    let mut replaces = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            "--left" => left = Some(arguments.value("--left")),
            "--formatter-jdk" => options.has_markdown = arguments.number::<u32>("--formatter-jdk") >= MARKDOWN_JDK,
            "--aosp" => options.unit = 2,
            "--skip-javadoc-formatting" => options.javadoc = false,
            "--skip-reflowing-long-strings" => options.reflows = false,
            "--replace" => replaces = true,
            other => arguments.unknown(other),
        }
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
