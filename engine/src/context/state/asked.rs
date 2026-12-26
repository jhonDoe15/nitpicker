//! What a call of the state command asks for.
use super::{LANGUAGES, PASS};
use crate::engine::{Options, stop};
use std::path::PathBuf;

pub struct Asked {
    pub out: String,
    pub project: PathBuf,
    pub files: Vec<String>,
    pub language: String,
    pub published: Vec<String>,
    pub other: Vec<String>,
    pub findings: bool,
    pub whole: bool,
    pub skipped_checks: bool,
    pub options: Options,
}

fn usage(reason: &str) -> ! {
    stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

pub fn listed_in(file: &str) -> Vec<String> {
    let text = crate::cli::args::read(file);
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .collect()
}

impl Asked {
    pub fn read(args: &[String]) -> Asked {
        let mut arguments = crate::cli::Args::new(PASS, args);
        let (mut out, mut project, mut files, mut language) = (None, None, None, None);
        let (mut findings, mut whole, mut skipped_checks) = (false, false, false);
        let (mut published, mut other) = (Vec::new(), Vec::new());
        let mut options = Options::default();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--out" => out = Some(arguments.value("--out")),
                "--project" => project = Some(arguments.value("--project")),
                "--files" => files = Some(arguments.value("--files")),
                "--findings" => findings = true,
                "--whole-project" => whole = true,
                "--skipped-checks" => skipped_checks = true,
                "--published" => published = listed_in(&arguments.value("--published")),
                "--other" => other = listed_in(&arguments.value("--other")),
                "--language" => language = Some(arguments.value("--language")),
                _ if crate::java::settings::argument(&mut arguments, &argument, &mut options) => {}
                _ => arguments.unknown(&argument),
            }
        }
        let out = arguments.required(out, "--out");
        let project = arguments.required(project, "--project");
        let files = arguments.required(files, "--files");
        let language = arguments.required(language, "--language");
        if !LANGUAGES.contains(&language.as_str()) {
            usage(&format!("--language must be one of {}", LANGUAGES.join(", ")));
        }
        let asked = Asked {
            out,
            project: std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}"))),
            files: listed_in(&files),
            language,
            published,
            other,
            findings,
            whole,
            skipped_checks,
            options,
        };
        asked.checked()
    }

    /// Stops when an option is given without the ones it needs.
    fn checked(self) -> Asked {
        if !self.whole && !(self.published.is_empty() && self.other.is_empty()) {
            usage("--other and --published need --whole-project");
        }
        if self.skipped_checks && !(self.whole && self.language == "java") {
            usage("--skipped-checks needs --whole-project and --language java");
        }
        self
    }
}
