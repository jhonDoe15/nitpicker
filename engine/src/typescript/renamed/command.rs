//! `typescript-renamed --files <list> --tree <folder> [--drop-rows] [--copies <tokens>] [--out <file>]`: writes each
//! listed file, with its names and values blanked, to its display path in the folder; with `--copies` only those that
//! can hold a copy of that many tokens. The output is the header line, then one line per file it hands back.
use super::copies::{run_length, sharing};
use crate::cli::args::{self, Args};
use crate::engine::report::{self, Reason};
use crate::typescript::{tree::Tree, with_parsed};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::Path;

const PASS: &str = "typescript-renamed";

fn blanked(path: &str, drops_rows: bool) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let whole = String::from_utf8_lossy(&bytes);
    let text = whole.strip_prefix('\u{feff}').unwrap_or(&whole);
    let mark = &whole[..whole.len() - text.len()];
    with_parsed(path, text, |file| {
        if file.panicked {
            return Err(file.errors.join("; "));
        }
        let blanked = super::normalized(text, &Tree::of(file.program), drops_rows);
        Ok(format!("{mark}{blanked}"))
    })
}

type Blanked = Result<String, String>;

/// Which files go to the folder: all that could be blanked, or those among them that can hold a copy.
fn written(files: &[(String, String)], texts: &[Blanked], copies: Option<usize>) -> Vec<bool> {
    let mut written: Vec<bool> = texts.iter().map(Result::is_ok).collect();
    let Some(tokens) = copies else {
        return written;
    };
    for markup in [false, true] {
        let pool: Vec<(usize, &String)> = (texts.iter().enumerate())
            .filter(|(at, _)| files[*at].1.ends_with('x') == markup)
            .filter_map(|(at, text)| Some((at, text.as_ref().ok()?)))
            .collect();
        let Some((first, _)) = pool.first() else { continue };
        let length = run_length(&files[*first].1, tokens);
        let read: Vec<&str> = pool.iter().map(|(_, text)| text.as_str()).collect();
        for ((at, _), shares) in pool.iter().zip(sharing(&read, length)) {
            written[*at] = shares;
        }
    }
    written
}

fn unwritable(target: &Path, problem: &std::io::Error) -> ! {
    args::fail(&format!("cannot write {}: {problem}", target.display()))
}

fn write_all(folder: &str, texts: &[(&String, &String)]) {
    let targets: Vec<_> = texts
        .iter()
        .map(|(display, _)| Path::new(folder).join(display))
        .collect();
    let parents: BTreeSet<_> = targets.iter().filter_map(|target| target.parent()).collect();
    for parent in parents {
        std::fs::create_dir_all(parent).unwrap_or_else(|problem| unwritable(parent, &problem));
    }
    targets.par_iter().zip(texts).for_each(|(target, (_, text))| {
        std::fs::write(target, text).unwrap_or_else(|problem| unwritable(target, &problem));
    });
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(PASS, rest);
    let (mut list, mut tree, mut out, mut drops_rows, mut copies) = (None, None, None, false, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--tree" => tree = Some(arguments.value("--tree")),
            "--out" => out = Some(arguments.value("--out")),
            "--drop-rows" => drops_rows = true,
            "--copies" => copies = Some(arguments.value("--copies")),
            other => arguments.unknown(other),
        }
    }
    let folder = arguments.required(tree, "--tree");
    let copies = copies.map(|tokens| {
        let read = tokens.parse::<usize>();
        read.unwrap_or_else(|_| args::fail(&format!("{PASS}: --copies {tokens} is no number")))
    });
    let files: Vec<(String, String)> = args::lines(&arguments.required(list, "--files"))
        .into_iter()
        .filter_map(|line| {
            line.split_once('\t')
                .map(|(path, display)| (path.to_string(), display.to_string()))
        })
        .collect();
    let texts: Vec<Blanked> = files
        .par_iter()
        .map(|(path, display)| {
            let text = crate::engine::guard::file(PASS, display, || blanked(path, drops_rows));
            text.and_then(|text| text)
        })
        .collect();
    let written = written(&files, &texts, copies);
    let kept = (files.iter().zip(&texts).zip(&written)).filter(|(_, written)| **written);
    let kept: Vec<_> = kept
        .filter_map(|(((_, display), text), _)| Some((display, text.as_ref().ok()?)))
        .collect();
    write_all(&folder, &kept);
    let mut lines = vec![report::header(PASS).to_string()];
    for ((_, display), text) in files.iter().zip(&texts) {
        if let Err(reason) = text {
            lines.push(report::fact_hand_back_line(display, Reason::Unparsed, Some(reason)).to_string());
        }
    }
    args::emit(out.as_deref(), &lines.join("\n"));
}
