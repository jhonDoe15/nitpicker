use crate::java::sources::{self, Module};
use crate::project::glob::Globs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(100);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    project_root: String,
    #[serde(default)]
    exceptions: Value,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default)]
    analyze_generated: bool,
    #[serde(default)]
    baseline: Value,
    /// The rules of `java-review`, for a run of the source rules instead of the reuse rules.
    pub review: Option<Vec<String>>,
    /// The modules of the build, absent while Gradle has yet to write them to `plan_file`.
    #[serde(default)]
    projects: Vec<Module>,
    plan_file: Option<String>,
}

#[derive(Serialize)]
pub struct Selection {
    pub files: Vec<(String, String)>,
    packages: Vec<(String, bool)>,
    exceptions: Value,
    baseline: Value,
    hashes: Vec<String>,
}

/// A module as the plan Gradle writes before it runs the tasks lists it.
#[derive(Deserialize)]
struct Planned {
    key: String,
    dir: String,
    manifest: Value,
}

fn module_of(planned: Planned, is_review: bool) -> Result<Module, String> {
    let mut manifest = planned.manifest;
    let qualifier = if planned.key == "root" { "" } else { &planned.dir };
    let listed = manifest.as_object_mut().ok_or("a module of the plan has no manifest")?;
    listed.insert("qualifier".to_string(), json!(qualifier));
    // The request a reuse run is checked against has no test roots, so a plan's must not leave files out.
    if !is_review {
        listed.remove("testSourceRoots");
        listed.remove("kotlinTestSourceRoots");
    }
    serde_json::from_value(manifest).map_err(|problem| format!("a module of the plan: {problem}"))
}

/// The modules of the plan, in the order Gradle's report lists them.
fn planned(plan: &str, is_review: bool) -> Result<Vec<Module>, String> {
    let mut entries: Vec<Planned> = serde_json::from_str(plan).map_err(|problem| format!("the plan: {problem}"))?;
    entries.sort_by(|left, right| crate::engine::collation::locale_compare(&left.key, &right.key));
    entries.into_iter().map(|entry| module_of(entry, is_review)).collect()
}

/// The request of the folder, once the plan it waits for is written.
pub fn awaited(folder: &Path) -> Result<Request, String> {
    let file = folder.join("request.json");
    let text = std::fs::read_to_string(&file).map_err(|problem| format!("cannot read the request: {problem}"))?;
    let mut request: Request = serde_json::from_str(&text).map_err(|problem| format!("the request: {problem}"))?;
    let Some(plan) = request.plan_file.take() else {
        return Ok(request);
    };
    while !Path::new(&plan).exists() {
        if !folder.exists() {
            return Err("the run was given up".to_string());
        }
        std::thread::sleep(POLL);
    }
    let text = std::fs::read_to_string(&plan).map_err(|problem| format!("cannot read the plan: {problem}"))?;
    request.projects = planned(&text, request.review.is_some())?;
    Ok(request)
}

pub fn write_whole<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|problem| problem.to_string())?;
    crate::engine::session::inbox::write_whole(file, &text)
        .map_err(|problem| format!("cannot write {}: {problem}", file.display()))
}

impl Request {
    /// The files the run reads, with the module of each for the reuse rules and the part for the source rules.
    fn files(&self) -> Result<Vec<(String, String)>, String> {
        if self.review.is_none() {
            return sources::select(&sources::Request {
                root: self.project_root.clone(),
                projects: self.projects.clone(),
                exclude: self.exclude.clone(),
                analyze_generated: self.analyze_generated,
            });
        }
        let listing = sources::Listing::of(Path::new(&self.project_root))?;
        let listed = sources::listed(&listing, &self.projects, &Globs::new(&self.exclude)?)?;
        let part = |listed: sources::Listed| {
            let module = listed.module.map_or_else(String::new, |at| format!(":{at}"));
            (listed.file, format!("{}{module}", listed.part))
        };
        Ok(listed.into_iter().map(part).collect())
    }

    pub fn selection(&self) -> Result<Selection, String> {
        let files = self.files()?;
        let hashes = files
            .iter()
            .map(|(file, _)| {
                let path = Path::new(&self.project_root).join(file);
                let bytes = std::fs::read(&path).map_err(|problem| format!("cannot read {file}: {problem}"))?;
                Ok(format!("{:x}", Sha256::digest(bytes)))
            })
            .collect::<Result<_, String>>()?;
        Ok(Selection {
            files,
            // The source rules do not read the packages, and their request leaves out whether a module is published.
            packages: match self.review {
                Some(_) => Vec::new(),
                None => self.projects.iter().map(Module::package).collect(),
            },
            exceptions: self.exceptions.clone(),
            baseline: self.baseline.clone(),
            hashes,
        })
    }

    /// The input of `java-review`.
    pub fn review_lines(&self, rules: &[String], selection: &Selection) -> String {
        let mut lines = format!("{}\n", json!({"checks": rules}));
        for (file, part) in &selection.files {
            let (part, module) = part
                .split_once(':')
                .map_or((part.as_str(), None), |(part, at)| (part, at.parse::<usize>().ok()));
            let path = Path::new(&self.project_root).join(file);
            let mut line = json!({"path": path, "display": file, "part": part});
            if let Some(module) = module {
                line["module"] = json!(module);
            }
            lines.push_str(&format!("{line}\n"));
        }
        lines
    }

    /// The input of `java-reuse-rules`.
    pub fn lines(&self, selection: &Selection) -> String {
        let roots: Vec<Value> = selection
            .packages
            .iter()
            .map(|(root, _)| json!({"root": root}))
            .collect();
        let mut first = json!({"exceptions": self.exceptions, "packages": roots});
        if !self.baseline.is_null() {
            first["baseline"] = self.baseline.clone();
        }
        let mut lines = format!("{first}\n");
        for (file, module) in &selection.files {
            let path = Path::new(&self.project_root).join(file);
            let line = json!({"path": path, "display": file, "module": module});
            lines.push_str(&format!("{line}\n"));
        }
        lines
    }
}
