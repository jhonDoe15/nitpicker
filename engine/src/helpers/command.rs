use super::{Index, Modules, Reach, Row, findings, groups, matches, rows, sources};
use crate::engine::report;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;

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

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files, mut language) = (None, None, None, None);
    let (mut modules, mut ask, mut probe, mut rules) = (None, None, false, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--language" => language = Some(arguments.value("--language")),
            "--modules" => modules = Some(arguments.value("--modules")),
            "--ask" => ask = Some(arguments.value("--ask")),
            "--findings" => probe = true,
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
    let written = |line: &String| line.rsplit_once('.').is_some_and(|(_, end)| extensions.contains(&end));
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
        .filter(|line| crate::context::command::inside(line) && written(line))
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
    let inline = rules.is_none_or(|chosen: String| chosen.split(',').any(|rule| rule == "helper-spelled"));
    let matches = if inline {
        matches(&index, &rows, &reach)
    } else {
        Vec::new()
    };
    let probed = probe.then(|| findings(&rows, &groups, &matches, &reach));
    let mut body =
        json!({ "language": language, "helpers": rows, "groups": groups, "matches": matches, "answers": asked });
    if let Some(found) = probed {
        body = json!({ "findings": found });
    }
    let output = report::facts(PASS, index.hand_backs, body);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
