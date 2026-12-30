use super::languages::{self, Listing};
use super::{Index, Modules, Reach, Row, findings, groups, matches, rows, rows_of_copies};
use crate::engine::report;
use crate::pass::{Kept, Opened, Step};
use serde::Deserialize;
use serde_json::json;
use std::path::{Path, PathBuf};

const PASS: &str = "helpers";
const LANGUAGES: &[(&str, &[&str])] = &[
    ("java", &["java"]),
    ("rust", &["rs"]),
    ("typescript", &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"]),
];

#[derive(Deserialize)]
struct Ask {
    from: String,
    helper: String,
}

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

fn read_json<Value: for<'de> Deserialize<'de> + Default>(path: Option<String>) -> Value {
    path.map_or_else(Value::default, |file| {
        let text = crate::cli::args::read(&file);
        serde_json::from_str(&text).unwrap_or_else(|problem| usage(&format!("{file}: {problem}")))
    })
}

struct Asked {
    out: String,
    project: PathBuf,
    names: Vec<String>,
    language: String,
    modules: Option<String>,
    questions: Option<String>,
    findings: bool,
    /// Whether `helper-spelled` is among the rules asked for.
    spelled: bool,
}

/// The listed files with one of the endings, by their path in the project.
fn listed(list: &str, project: &Path, extensions: &[&str]) -> Vec<String> {
    let written = |line: &String| line.rsplit_once('.').is_some_and(|(_, end)| extensions.contains(&end));
    let relative = |line: String| match Path::new(&line).strip_prefix(project) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => line,
    };
    crate::cli::args::read(list)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| relative(line.replace('\\', "/")))
        .filter(|line| crate::context::command::inside(line) && written(line))
        .collect()
}

impl Asked {
    fn read(args: &[String]) -> Asked {
        let mut arguments = crate::cli::Args::new(PASS, args);
        let (mut out, mut project, mut files, mut language) = (None, None, None, None);
        let (mut modules, mut questions, mut findings, mut rules) = (None, None, false, None);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--out" => out = Some(arguments.value("--out")),
                "--project" => project = Some(arguments.value("--project")),
                "--files" => files = Some(arguments.value("--files")),
                "--language" => language = Some(arguments.value("--language")),
                "--modules" => modules = Some(arguments.value("--modules")),
                "--ask" => questions = Some(arguments.value("--ask")),
                "--findings" => findings = true,
                "--rules" => rules = Some(arguments.value("--rules")),
                _ => arguments.unknown(&argument),
            }
        }
        let out = arguments.required(out, "--out");
        let project = arguments.required(project, "--project");
        let list = arguments.required(files, "--files");
        let language = arguments.required(language, "--language");
        let Some((_, extensions)) = LANGUAGES.iter().find(|(known, _)| *known == language) else {
            let known: Vec<&str> = LANGUAGES.iter().map(|(known, _)| *known).collect();
            usage(&format!("--language must be one of {}", known.join(", ")));
        };
        let project = std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}")));
        Asked {
            out,
            names: listed(&list, &project, extensions),
            project,
            language,
            modules,
            questions,
            findings,
            spelled: rules.is_none_or(|chosen: String| chosen.split(',').any(|rule| rule == "helper-spelled")),
        }
    }
}

fn answer(asked: Asked, index: Index, modules: &Modules) {
    let only_copies = asked.findings && !asked.spelled && asked.questions.is_none();
    let rows: Vec<Row> = if only_copies {
        rows_of_copies(&index.sources)
    } else {
        rows(&index.sources)
    };
    let reach = Reach::new(&index, modules);
    let groups = groups(&rows, &reach);
    let answers: Vec<serde_json::Value> = read_json::<Vec<Ask>>(asked.questions)
        .into_iter()
        .map(|question| {
            let helper = rows.iter().find(|row| row.id == question.helper);
            let answer = helper.map(|helper| reach.ask(&question.from, helper));
            json!({ "from": question.from, "helper": question.helper, "answer": answer })
        })
        .collect();
    let matches = if asked.spelled {
        matches(&index, &rows, &reach)
    } else {
        Vec::new()
    };
    let body = if asked.findings {
        json!({ "findings": findings(&rows, &groups, &matches, &reach) })
    } else {
        json!({
            "language": asked.language,
            "helpers": rows,
            "groups": groups,
            "matches": matches,
            "answers": answers,
        })
    };
    let output = report::facts(PASS, index.hand_backs, body);
    crate::cli::args::write(
        &asked.out,
        &format!("{}\n", serde_json::to_string(&output).expect("json")),
    );
}

struct Helpers {
    asked: Asked,
    listing: Listing,
    read: Kept<languages::Read>,
}

impl Step for Helpers {
    fn files(&self) -> Vec<PathBuf> {
        let Asked { project, names, .. } = &self.asked;
        names.iter().map(|name| project.join(name)).collect()
    }

    fn read(&self, at: usize, file: &Opened) {
        let read = languages::read(&self.listing, &self.asked.names[at], file);
        self.read.keep(at, read);
    }

    fn finish(self: Box<Self>) {
        let Helpers { asked, listing, read } = *self;
        let read = asked.names.iter().cloned().zip(read.into_files());
        let index = languages::index(&asked.language, read);
        answer(asked, index, &listing.modules);
    }
}

pub fn step(args: &[String]) -> Box<dyn Step> {
    let mut asked = Asked::read(args);
    let modules: Modules = read_json::<Option<Modules>>(asked.modules.take())
        .unwrap_or_else(|| Modules::found(&asked.project, &asked.names));
    let listing = Listing {
        project: asked.project.clone(),
        language: asked.language.clone(),
        files: asked.names.iter().cloned().collect(),
        modules,
    };
    let read = Kept::of(asked.names.len());
    Box::new(Helpers { asked, listing, read })
}
