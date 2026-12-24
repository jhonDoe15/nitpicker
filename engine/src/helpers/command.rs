use super::{Answer, Group, Index, Match, Modules, Reach, Row, groups, matches, rows, sources};
use crate::engine::report;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

const PASS: &str = "helpers";
const LANGUAGES: &[&str] = &["java", "rust", "typescript"];
const COPY: &str = "helper-copy";
const SPELLED: &str = "helper-spelled";
const ESTABLISHED: usize = 2;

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

fn findings(rows: &[Row], groups: &[Group], matches: &[Match]) -> serde_json::Value {
    let by_id: HashMap<&str, &Row> = rows.iter().rev().map(|row| (row.id.as_str(), row)).collect();
    let row = |id: &str| by_id.get(id).copied();
    let mut found = Vec::new();
    for group in groups {
        let Some(shared) = group.shared.as_deref().and_then(row) else {
            continue;
        };
        if !group.exact {
            continue;
        }
        for other in group.members.iter().filter(|id| **id != shared.id).filter_map(|id| row(id)) {
            let message = format!("Same body as `{}` in {}, which this file can call.", shared.name, shared.file);
            found
                .push(json!({ "file": other.file, "rule": COPY, "line": other.line, "column": 1, "message": message }));
        }
    }
    let fitting = |one: &&Match| {
        let typed = one.arguments.iter().all(|argument| argument.pure && argument.fits != Some(false));
        typed && one.callers >= ESTABLISHED && matches!(one.answer, Answer::Yes { .. })
    };
    for one in matches.iter().filter(fitting) {
        let Some(helper) = row(&one.helper) else {
            continue;
        };
        let message = format!("Spells out `{}` of {}, which this file can call.", helper.name, helper.file);
        found.push(json!({ "file": one.file, "rule": SPELLED, "line": one.line, "column": 1, "message": message }));
    }
    serde_json::Value::Array(found)
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files, mut language) = (None, None, None, None);
    let (mut modules, mut ask, mut probe) = (None, None, false);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--language" => language = Some(arguments.value("--language")),
            "--modules" => modules = Some(arguments.value("--modules")),
            "--ask" => ask = Some(arguments.value("--ask")),
            "--findings" => probe = true,
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let language = arguments.required(language, "--language");
    if !LANGUAGES.contains(&language.as_str()) {
        usage(&format!("--language must be one of {}", LANGUAGES.join(", ")));
    }
    let project = std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}")));
    let listed = crate::cli::args::read(&list);
    let names: Vec<String> = listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .map(|line| {
            std::path::Path::new(&line)
                .strip_prefix(&project)
                .map_or(line.clone(), |relative| relative.to_string_lossy().replace('\\', "/"))
        })
        .filter(|line| crate::context::command::inside(line))
        .collect();
    let modules: Modules = read_json::<Option<Modules>>(modules).unwrap_or_else(|| Modules::found(&project, &names));
    let index: Index = sources(&project, &language, &names, &modules);
    let rows: Vec<Row> = index.sources.par_iter().flat_map(rows).collect();
    let reach = Reach::new(&index, &modules);
    let groups = groups(&rows, &reach);
    let asked: Vec<serde_json::Value> = read_json::<Vec<Ask>>(ask)
        .into_iter()
        .map(|question| {
            let helper = rows.iter().find(|row| row.id == question.helper);
            let answer = helper.map(|helper| reach.ask(&question.from, helper));
            json!({ "from": question.from, "helper": question.helper, "answer": answer })
        })
        .collect();
    let matches = matches(&index, &rows, &reach);
    let probed = probe.then(|| findings(&rows, &groups, &matches));
    let mut body =
        json!({ "language": language, "helpers": rows, "groups": groups, "matches": matches, "answers": asked });
    if let Some(found) = probed {
        body = json!({ "findings": found });
    }
    let output = report::facts(PASS, index.hand_backs, body);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
