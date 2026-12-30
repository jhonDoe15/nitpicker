//! `typescript-renamed --files <list> --tree <folder> [--drop-rows] [--out <file>]`: writes each listed file, with its
//! names and values blanked, to its display path in the folder. The output is the header line, then one line per file it
//! hands back.
use super::blanked;
use crate::cli::args::{self, Args};
use crate::engine::report::{self, Reason};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::Path;

const PASS: &str = "typescript-renamed";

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
    let (mut list, mut tree, mut out, mut drops_rows) = (None, None, None, false);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--files" => list = Some(arguments.value("--files")),
            "--tree" => tree = Some(arguments.value("--tree")),
            "--out" => out = Some(arguments.value("--out")),
            "--drop-rows" => drops_rows = true,
            other => arguments.unknown(other),
        }
    }
    let folder = arguments.required(tree, "--tree");
    let files: Vec<(String, String)> = args::lines(&arguments.required(list, "--files"))
        .into_iter()
        .filter_map(|line| {
            line.split_once('\t')
                .map(|(path, display)| (path.to_string(), display.to_string()))
        })
        .collect();
    let texts: Vec<Result<String, String>> = files
        .par_iter()
        .map(|(path, display)| {
            let text = crate::engine::guard::file(PASS, display, || blanked(path, drops_rows));
            text.and_then(|text| text)
        })
        .collect();
    let kept: Vec<_> = (files.iter().zip(&texts))
        .filter_map(|((_, display), text)| Some((display, text.as_ref().ok()?)))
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
