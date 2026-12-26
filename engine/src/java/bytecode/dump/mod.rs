//! `bytecode-dump [--digest] [--stats] [--interpreter source|basic|none] [--skip-frames] [--only <text>] <jar,
//! folder or class file>...`: prints what the reader and the frame analysis give for every class, as text that
//! `engine/parity/bytecode/Dump.java` prints from ASM for the same input. With `--digest` each class is one line
//! with the SHA-256 of its text; with `--stats` only totals are printed. Methods the analysis cannot analyse say
//! `unanalyzable`.
mod text;

use super::analysis::basic::{BasicInterpreter, BasicValue};
use super::analysis::source::{SourceInterpreter, SourceValue};
use super::analysis::{self, Frame, Interpreter};
use super::class::{ClassFile, Method, Options};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::fmt::Write;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Values {
    Source,
    Basic,
    None,
}

fn frames<I: Interpreter>(
    out: &mut String,
    owner: &str,
    method: &Method,
    mut interpreter: I,
    show: impl Fn(&I::Value) -> String,
) {
    let found: Vec<Option<Frame<I::Value>>> = if let Ok(found) = analysis::analyze(owner, method, &mut interpreter) {
        found
    } else {
        out.push_str(" unanalyzable\n");
        return;
    };
    for (index, frame) in found.iter().enumerate() {
        let Some(frame) = frame else {
            writeln!(out, " @{index} -").unwrap();
            continue;
        };
        let side = |values: &[I::Value]| values.iter().map(&show).collect::<Vec<_>>().join(" ");
        writeln!(out, " @{index} {}|{}", side(frame.locals()), side(frame.stack())).unwrap();
    }
}

fn source(value: &SourceValue) -> String {
    let producers: Vec<String> = value.producers().iter().map(u32::to_string).collect();
    format!("{}{{{}}}", value.size, producers.join(","))
}

fn basic(value: &BasicValue) -> String {
    let letter = match value {
        BasicValue::Uninitialized => ".",
        BasicValue::Int => "I",
        BasicValue::Float => "F",
        BasicValue::Long => "J",
        BasicValue::Double => "D",
        BasicValue::Reference => "R",
        BasicValue::ReturnAddress => "V",
    };
    letter.to_string()
}

/// The text of a class, and notes for stderr: why the class is unreadable.
fn class_text(data: &[u8], options: Options, values: Values) -> (String, Vec<String>) {
    let class = match ClassFile::read(data, options) {
        Ok(class) => class,
        Err(reason) => return ("unreadable\n".to_string(), vec![format!("unreadable: {}", reason.0)]),
    };
    let mut out = String::new();
    text::header(&mut out, &class);
    for method in &class.methods {
        text::method(&mut out, method);
        match values {
            Values::Source => frames(&mut out, &class.name, method, SourceInterpreter, source),
            Values::Basic => frames(&mut out, &class.name, method, BasicInterpreter, basic),
            Values::None => {}
        }
    }
    (out, Vec::new())
}

fn fail(message: &str) -> ! {
    eprintln!("bytecode-dump: {message}");
    std::process::exit(2)
}

/// The class files of an input, by entry name: the entries of a jar, the files under a folder, or one file.
fn classes(input: &str, found: &mut Vec<(String, Vec<u8>)>) {
    let path = Path::new(input);
    if path.is_dir() {
        for entry in walkdir::WalkDir::new(path).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() && entry.path().extension().is_some_and(|extension| extension == "class") {
                let relative = entry.path().strip_prefix(path).unwrap_or(entry.path());
                let name = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                found.push((
                    name,
                    std::fs::read(entry.path()).unwrap_or_else(|_| fail(&format!("cannot read {input}"))),
                ));
            }
        }
    } else if input.ends_with(".class") {
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        found.push((
            name,
            std::fs::read(path).unwrap_or_else(|_| fail(&format!("cannot read {input}"))),
        ));
    } else {
        let file = std::fs::File::open(path).unwrap_or_else(|_| fail(&format!("cannot read {input}")));
        let mut archive = zip::ZipArchive::new(file).unwrap_or_else(|_| fail(&format!("{input} is not a jar")));
        for index in 0..archive.len() {
            let Ok(mut entry) = archive.by_index(index) else {
                continue;
            };
            let Some(name) = entry
                .name()
                .ok()
                .map(Cow::into_owned)
                .filter(|name| name.ends_with(".class"))
            else {
                continue;
            };
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_ok() {
                found.push((name, bytes));
            }
        }
    }
}

struct Asked {
    digest: bool,
    stats: bool,
    values: Values,
    options: Options,
    only: Option<String>,
    found: Vec<(String, Vec<u8>)>,
}

impl Asked {
    fn read(args: &[String]) -> Asked {
        let mut asked = Asked {
            digest: false,
            stats: false,
            values: Values::Source,
            options: Options::default(),
            only: None,
            found: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(argument) = args.next() {
            let mut value = || {
                args.next()
                    .unwrap_or_else(|| fail(&format!("{argument} needs a value")))
            };
            match argument.as_str() {
                "--digest" => asked.digest = true,
                "--stats" => asked.stats = true,
                "--skip-frames" => asked.options.skip_frames = true,
                "--interpreter" => asked.values = Values::named(value()),
                "--only" => asked.only = Some(value().clone()),
                flag if flag.starts_with("--") => fail(&format!("unknown argument {flag}")),
                input => classes(input, &mut asked.found),
            }
        }
        let Asked { found, only, .. } = &mut asked;
        found.retain(|(name, _)| only.as_ref().is_none_or(|only| name.contains(only.as_str())));
        found.sort_by(|first, second| first.0.cmp(&second.0));
        asked
    }

    fn shown(&self, data: &[u8]) -> (String, Vec<String>) {
        let (text, notes) = class_text(data, self.options, self.values);
        if !self.digest {
            return (text, notes);
        }
        let hash = Sha256::digest(text.as_bytes());
        (hash.iter().map(|byte| format!("{byte:02x}")).collect(), notes)
    }
}

impl Values {
    fn named(name: &str) -> Values {
        match name {
            "source" => Values::Source,
            "basic" => Values::Basic,
            "none" => Values::None,
            other => fail(&format!("unknown interpreter {other}")),
        }
    }
}

pub fn run(args: &[String]) {
    let asked = Asked::read(args);
    if asked.stats {
        return print_stats(&asked.found, asked.options);
    }
    let shown: Vec<_> = asked.found.par_iter().map(|(_, data)| asked.shown(data)).collect();
    let mut out = String::new();
    for ((name, _), (text, notes)) in asked.found.iter().zip(&shown) {
        let name = text::escaped(name);
        for note in notes {
            eprintln!("{name} {note}");
        }
        if asked.digest {
            writeln!(out, "digest {name} {text}").unwrap();
        } else {
            writeln!(out, "entry {name}\n{text}").unwrap();
        }
    }
    print!("{out}");
}

/// `--stats`: decodes every class and analyses every method with the source interpreter, and prints only totals.
fn print_stats(found: &[(String, Vec<u8>)], options: Options) {
    let count = |(_, data): &(String, Vec<u8>)| {
        let Ok(class) = ClassFile::read(data, options) else {
            return [1, 1, 0, 0, 0, 0];
        };
        let mut totals = [1, 0, 0, 0, 0, 0];
        for method in class.methods.iter().filter(|method| method.code.is_some()) {
            totals[2] += 1;
            totals[3] += method.code.as_ref().map_or(0, |code| code.nodes.len());
            match analysis::analyze(&class.name, method, &mut SourceInterpreter) {
                Ok(frames) => totals[4] += frames.iter().flatten().count(),
                Err(_) => totals[5] += 1,
            }
        }
        totals
    };
    let add = |first: [usize; 6], second: [usize; 6]| std::array::from_fn(|at| first[at] + second[at]);
    let [classes, unreadable, methods, nodes, frames, failed] = found.par_iter().map(count).reduce(|| [0; 6], add);
    println!(
        "classes {classes} unreadable {unreadable} methods {methods} nodes {nodes} frames {frames} unanalyzable {failed}"
    );
}
