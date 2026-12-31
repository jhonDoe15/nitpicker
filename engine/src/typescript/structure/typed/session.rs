//! Asks the compiler for what the checks need of the project's types: on the run's shared server when there is one,
//! else on a compiler of its own.
use super::Given;
use super::unused::Registry;
use crate::project::design::facts::{Callable, Type};
use crate::typescript::typed::serve::{self, Request};
use crate::typescript::typed::{Options, design, unused_api};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

const UNUSED_API: &str = "unused-api";
const DESIGN: &str = "design";

/// What the design check adds to a fact so that this side can tell whether users of the project see it.
#[derive(Deserialize)]
pub struct ExportedAs {
    pub file: String,
    pub names: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exposed<Fact> {
    #[serde(flatten)]
    pub fact: Fact,
    pub module_file: Option<String>,
    pub exported_as: Option<ExportedAs>,
}

#[derive(Default, Deserialize)]
pub struct Design {
    pub types: Vec<Exposed<Type>>,
    pub callables: Vec<Exposed<Callable>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Checks {
    pub unused_api: Registry,
    pub design: Design,
}

#[derive(Deserialize)]
struct Report {
    checks: Checks,
}

pub struct Asked {
    pub config: String,
    pub unused_api: unused_api::Input,
    pub design: design::Input,
}

fn written<Input: Serialize>(folder: &Path, name: &str, input: &Input) -> Result<String, String> {
    let file = folder.join(name);
    let write = || {
        let mut out = BufWriter::new(File::create(&file)?);
        serde_json::to_writer(&mut out, input)?;
        out.flush()
    };
    let shown = file.to_string_lossy().into_owned();
    write().map_err(|problem: std::io::Error| format!("cannot write {shown}: {problem}"))?;
    Ok(shown)
}

impl Asked {
    /// Whether the project has no code of its own that could be judged.
    pub fn is_empty(&self) -> bool {
        self.design.files.is_empty() && !self.unused_api.files.values().any(|file| file.ownable)
    }

    /// Waits for the compiler, so it should not run on a thread that others wait for.
    pub fn answer(&self, given: &Given, work: &Path) -> Result<Checks, String> {
        let config = work.join("typed-tsconfig.json");
        std::fs::write(&config, &self.config)
            .map_err(|problem| format!("cannot write {}: {problem}", config.display()))?;
        let inputs = [
            (UNUSED_API, written(work, "unused-api.json", &self.unused_api)?),
            (DESIGN, written(work, "design.json", &self.design)?),
        ];
        let out = work.join("typed.json").to_string_lossy().into_owned();
        let request = Request {
            compiler: given.compiler.clone(),
            project: Some(config.to_string_lossy().into_owned()),
            out: Some(out.clone()),
            checks: inputs.iter().map(|(check, _)| check.to_string()).collect(),
            options: Options {
                inputs: inputs
                    .into_iter()
                    .map(|(check, file)| (check.to_string(), file))
                    .collect(),
                ..Options::default()
            },
            server: None,
        };
        let shared = given
            .server
            .as_ref()
            .and_then(|server| serve::forward(server, &request).ok());
        let answer = shared.unwrap_or_else(|| serve::answer(&request, &mut None));
        if answer.status != 0 {
            return Err(answer.stderr.trim().to_string());
        }
        let text = std::fs::read(&out).map_err(|problem| format!("cannot read {out}: {problem}"))?;
        let report: Report =
            serde_json::from_slice(&text).map_err(|problem| format!("cannot read {out}: {problem}"))?;
        Ok(report.checks)
    }
}
