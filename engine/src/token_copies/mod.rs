//! `token-copies --in <file> [--out <file>]`: the copies of code that jscpd 5.0.16 finds, by its own crates on the
//! engine's parser. Files are found, read and compared as its program does. Each input line holds the settings of one
//! scan and gets one line of answer. A scan may name TypeScript files to compare once more with their names and values
//! blanked, which needs no files on disk.
mod blanked;
mod scan;
mod settings;
mod sources;

use crate::cli::args::{self, Args};
use serde_json::{Value, json};
use settings::Settings;

const PASS: &str = "token-copies";

fn scanned(settings: &Settings) -> Result<Value, String> {
    let found = scan::copies(settings, sources::on_disk(settings))?;
    let mut answer = json!({ "sources": found.sources, "duplicates": found.duplicates });
    if let Some(renamed) = &settings.renamed {
        let (texts, unparsed) = blanked::texts(settings, renamed);
        let settings = settings.for_renamed(renamed);
        let found = scan::copies(&settings, sources::in_memory(&settings, texts))?;
        answer["renamed"] = json!({ "duplicates": found.duplicates, "unparsed": unparsed });
    }
    Ok(answer)
}

/// The paths of a scan are read from its own folder, since the globs are matched against the paths as they are walked.
fn answered(line: &str) -> Value {
    let settings: Settings = serde_json::from_str(line)
        .unwrap_or_else(|problem| args::fail(&format!("{PASS}: a line holds no settings: {problem}")));
    std::env::set_current_dir(&settings.project)
        .unwrap_or_else(|problem| args::fail(&format!("cannot open {}: {problem}", settings.project.display())));
    scanned(&settings).unwrap_or_else(|problem| json!({ "problem": problem }))
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(PASS, rest);
    let (mut input, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--in" => input = Some(arguments.value("--in")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let lines = args::lines(&arguments.required(input, "--in"));
    let answers: Vec<String> = lines.iter().map(|line| answered(line).to_string()).collect();
    args::emit(out.as_deref(), &answers.join("\n"));
}
