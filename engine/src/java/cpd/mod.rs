//! `cpd --report <cpd.xml> [--tokens <n>] <source dir>...`: nitpicker's CPD step (`CpdReport.java`: PMD CPD,
//! 100 tokens, identifiers and literals anonymized) without a JVM, writing the `cpd.xml` PMD writes, without the
//! code fragments and the time stamp. A file PMD's lexer stops in becomes an `<error>` of the report, and a file
//! `CpdReport` skips (a malformed Unicode escape, a symbolic link loop) a line of `cpd-skipped.txt`, as with PMD.
//! Exit status 3 (with the reason on stderr) means "leave this one to CPD": a directory or file that cannot be
//! read, or a file on which PMD's constructor detector would fail the whole run.
use std::fmt::Write as _;

mod errors;
mod letters;
mod lexer;
mod matches;
mod numbers;
mod text;
mod tokens;

use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const LEAVE_TO_CPD: i32 = 3;

fn leave(reason: &str) -> ! {
    crate::engine::stop::stop(LEAVE_TO_CPD, &format!("nitpicker-engine cpd: {reason}"))
}

/// The Java files under the roots as `CpdReport.sourceFiles` walks them (`Files.walkFileTree`, links followed): a
/// file reached twice (through a link or two roots) kept once at the first path seen, then sorted; a directory that
/// is one of its own ancestors skipped with a `cpd-skipped.txt` line; a broken link ignored.
fn java_files(roots: &[PathBuf], skipped: &mut Vec<String>) -> Vec<String> {
    let mut walk = Walk {
        files: Vec::new(),
        real: std::collections::HashSet::new(),
        skipped,
    };
    for root in roots {
        walk.visit(root, &mut Vec::new());
    }
    let mut files = walk.files;
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    files
}

struct Walk<'a> {
    files: Vec<String>,
    real: std::collections::HashSet<PathBuf>,
    skipped: &'a mut Vec<String>,
}

impl Walk<'_> {
    fn visit(&mut self, path: &Path, ancestors: &mut Vec<PathBuf>) {
        let shown = path.display().to_string();
        let Ok(metadata) = std::fs::metadata(path) else {
            if std::fs::symlink_metadata(path).is_err() {
                leave(&format!("cannot read {shown}"));
            }
            return;
        };
        let real =
            std::fs::canonicalize(path).unwrap_or_else(|problem| leave(&format!("cannot resolve {shown}: {problem}")));
        if metadata.is_dir() {
            if ancestors.contains(&real) {
                self.skipped.push(format!("{shown}: symbolic link loop"));
                return;
            }
            let entries =
                std::fs::read_dir(path).unwrap_or_else(|problem| leave(&format!("cannot walk {shown}: {problem}")));
            ancestors.push(real);
            for entry in entries {
                let entry = entry.unwrap_or_else(|problem| leave(&format!("cannot walk {shown}: {problem}")));
                self.visit(&entry.path(), ancestors);
            }
            ancestors.pop();
        } else if metadata.is_file() && shown.ends_with(".java") && self.real.insert(real) {
            self.files.push(shown);
        }
    }
}

fn file_tokens(file: &str, source: &str, detector: tokens::Detector) -> (tokens::Read, tokens::Detector) {
    let tokenized = crate::engine::guard::file("cpd", file, || tokens::file_tokens(file, source, detector));
    let tokenized = tokenized.unwrap_or_else(|reason| leave(&format!("{file}: {reason}")));
    tokenized.unwrap_or_else(|| leave(&format!("PMD would fail the run on {file}")))
}

/// Every file from a fresh constructor detector in parallel, then in order: a file after one that left a type
/// open is read again from that state, as PMD's one detector for the whole run sees it.
fn tokenize(files: &[String]) -> Vec<tokens::Read> {
    let fresh: Vec<(String, tokens::Read, tokens::Detector)> = files
        .par_iter()
        .map(|file| {
            let bytes = std::fs::read(Path::new(file))
                .unwrap_or_else(|problem| leave(&format!("cannot read {file}: {problem}")));
            let source = errors::decoded(&bytes);
            let (read, end) = file_tokens(file, &source, tokens::Detector::default());
            (source, read, end)
        })
        .collect();
    let mut state = tokens::Detector::default();
    let mut out = Vec::with_capacity(files.len());
    for (file, (source, read, end)) in files.iter().zip(fresh) {
        if state.is_fresh() {
            state = state.then(&end);
            out.push(read);
        } else {
            let (read, end) = file_tokens(file, &source, state);
            state = end;
            out.push(read);
        }
    }
    out
}

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const HEAD: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n",
    "<pmd-cpd xmlns=\"https://pmd-code.org/schema/cpd-report\" pmdVersion=\"7.16.0\" version=\"1.0.0\">\n",
);

/// A token's file, and where it begins and ends as line and column.
type Place = (u32, (u32, u32), (u32, u32));

fn asked(args: &[String]) -> (String, usize, Vec<PathBuf>) {
    let mut arguments = crate::cli::Args::new("cpd", args);
    let mut report: Option<String> = None;
    let mut window = 100usize;
    let mut roots = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--report" => report = Some(arguments.value("--report")),
            "--tokens" => window = arguments.number("--tokens"),
            _ => roots.push(PathBuf::from(arguments.positional(argument))),
        }
    }
    (arguments.required(report, "--report"), window, roots)
}

/// One number per different image over all files, and a 0 after each file, with the place of each.
fn numbered(tokenized: &[tokens::FileTokens]) -> (matches::Code, Vec<Place>) {
    let mut ids: HashMap<&str, i32> = HashMap::new();
    let mut code = matches::Code { ids: Vec::new() };
    let mut places = Vec::new();
    for (file, tokens) in tokenized.iter().enumerate() {
        let mut global: Vec<i32> = vec![0; tokens.names.len()];
        let mut number = |&name: &u32| {
            let known = &mut global[name as usize];
            if *known == 0 {
                let next = ids.len() as i32 + 1;
                *known = *ids.entry(tokens.names[name as usize].as_str()).or_insert(next);
            }
            *known
        };
        let assigned: Vec<i32> = tokens.requests.iter().map(&mut number).collect();
        for entry in &tokens.entries {
            code.ids.push(assigned[entry.image as usize]);
            places.push((file as u32, entry.begin, entry.end));
        }
        let end = tokens.entries.last().map_or((1, 1), |entry| entry.end);
        code.ids.push(0);
        places.push((file as u32, end, end));
    }
    (code, places)
}

fn duplication(xml: &mut String, found: &matches::Match, places: &[Place], files: &[String]) {
    let first = *found.marks.first().expect("a match has marks") as usize;
    let last = first + found.tokens as usize - 1;
    let lines = places[last].2.0 - places[first].1.0 + 1;
    let _ = writeln!(xml, "   <duplication lines=\"{lines}\" tokens=\"{}\">", found.tokens);
    for &mark in &found.marks {
        let (start, end) = (mark as usize, mark as usize + found.tokens as usize - 1);
        let (file, (line, column), _) = places[start];
        let (_, _, (end_line, end_column)) = places[end];
        let _ = writeln!(
            xml,
            "      <file begintoken=\"{start}\" column=\"{column}\" endcolumn=\"{end_column}\" endline=\"{end_line}\" \
             endtoken=\"{end}\" line=\"{line}\" path=\"{}\"/>",
            escaped(&files[file as usize])
        );
    }
    xml.push_str("   </duplication>\n");
}

/// The files left out, one a line, beside the report.
fn write_skipped(report: &str, skipped: &[String]) {
    if skipped.is_empty() {
        return;
    }
    let list = Path::new(report).with_file_name("cpd-skipped.txt");
    let text: String = skipped.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&list, text).unwrap_or_else(|problem| leave(&format!("cannot write {}: {problem}", list.display())));
}

pub fn run(args: &[String]) {
    let (report, window, roots) = asked(args);
    let started = std::time::Instant::now();
    let mut skipped = Vec::new();
    let walked = java_files(&roots, &mut skipped);
    let read = tokenize(&walked);
    let mut files = Vec::new();
    let mut tokenized = Vec::new();
    let mut lexical: Vec<(String, String)> = Vec::new();
    for (file, read) in walked.into_iter().zip(read) {
        match read {
            tokens::Read::Tokens(tokens) => {
                files.push(file);
                tokenized.push(tokens);
            }
            tokens::Read::Stopped(message) => lexical.push((file, message)),
            tokens::Read::Skipped(line) => skipped.push(line),
        }
    }
    if let Some(dump) = crate::engine::settings::debug_value("cpd-tokens") {
        dump_tokens(dump, &files, &tokenized);
    }
    let (code, places) = numbered(&tokenized);
    let found = matches::find(&code, window);
    let mut xml = String::from(HEAD);
    for (file, tokens) in files.iter().zip(&tokenized) {
        let _ = writeln!(
            xml,
            "   <file path=\"{}\" totalNumberOfTokens=\"{}\"/>",
            escaped(file),
            tokens.entries.len()
        );
    }
    for found in &found {
        duplication(&mut xml, found, &places, &files);
    }
    for (file, message) in &lexical {
        let _ = writeln!(
            xml,
            "   <error filename=\"{}\" msg=\"{}\"/>",
            escaped(file),
            escaped(message)
        );
    }
    xml.push_str("</pmd-cpd>\n");
    crate::engine::cancel::before_write();
    write_skipped(&report, &skipped);
    std::fs::write(&report, xml).unwrap_or_else(|problem| leave(&format!("cannot write {report}: {problem}")));
    eprintln!(
        "{} files, {} tokens, {} duplications; {:.0} ms",
        files.len(),
        code.ids.len(),
        found.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
}

/// `--debug cpd-tokens=<file>`: every token as `image, line, column, end line, end column`, a block per file.
fn dump_tokens(path: &str, files: &[String], tokenized: &[tokens::FileTokens]) {
    let mut out = String::new();
    for (file, tokens) in files.iter().zip(tokenized) {
        let _ = writeln!(out, "FILE\t{file}");
        for entry in &tokens.entries {
            let (line, column) = entry.begin;
            let (end_line, end_column) = entry.end;
            let _ = writeln!(
                out,
                "{}\t{line}\t{column}\t{end_line}\t{end_column}",
                tokens.image(entry)
            );
        }
        let (line, column) = tokens.entries.last().map_or((1, 1), |entry| entry.end);
        let _ = writeln!(out, "EOF\t{line}\t{column}\t{line}\t{column}");
    }
    std::fs::write(path, out).unwrap_or_else(|problem| leave(&format!("cannot write {path}: {problem}")));
}
