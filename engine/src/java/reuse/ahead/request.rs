use crate::java::sources::{self, Module};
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

fn module_of(planned: Planned) -> Result<Module, String> {
    let mut manifest = planned.manifest;
    let qualifier = if planned.key == "root" { "" } else { &planned.dir };
    let listed = manifest.as_object_mut().ok_or("a module of the plan has no manifest")?;
    listed.insert("qualifier".to_string(), json!(qualifier));
    // The request the run is checked against has no test roots, so a plan's must not leave files out.
    listed.remove("testSourceRoots");
    listed.remove("kotlinTestSourceRoots");
    serde_json::from_value(manifest).map_err(|problem| format!("a module of the plan: {problem}"))
}

/// The modules of the plan, in the order Gradle's report lists them.
fn planned(plan: &str) -> Result<Vec<Module>, String> {
    let mut entries: Vec<Planned> = serde_json::from_str(plan).map_err(|problem| format!("the plan: {problem}"))?;
    entries.sort_by(|left, right| crate::engine::collation::locale_compare(&left.key, &right.key));
    entries.into_iter().map(module_of).collect()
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
    request.projects = planned(&text)?;
    Ok(request)
}

pub fn write_whole<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|problem| problem.to_string())?;
    crate::engine::session::inbox::write_whole(file, &text)
        .map_err(|problem| format!("cannot write {}: {problem}", file.display()))
}

impl Request {
    pub fn selection(&self) -> Result<Selection, String> {
        let files = sources::select(&sources::Request {
            root: self.project_root.clone(),
            projects: self.projects.clone(),
            exclude: self.exclude.clone(),
            analyze_generated: self.analyze_generated,
        })?;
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
            packages: self.projects.iter().map(Module::package).collect(),
            exceptions: self.exceptions.clone(),
            baseline: self.baseline.clone(),
            hashes,
        })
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
