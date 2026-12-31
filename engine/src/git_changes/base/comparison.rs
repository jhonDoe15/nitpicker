use crate::git_changes::run::{self, Failure};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub requested_base_ref: String,
    pub resolved_base_sha: String,
    pub merge_base_sha: String,
    pub head_sha: String,
}

pub fn resolve(root: &Path, requested: &str) -> Result<Comparison, Failure> {
    let commit = format!("{requested}^{{commit}}");
    let resolved = match run::line(root, &["rev-parse", "--verify", "--end-of-options", &commit]) {
        Ok(found) => found,
        Err(_) => {
            let advice = fetch_advice(root, requested)?;
            return Err(Failure {
                message: format!("Cannot resolve base ref \"{requested}\". {advice}"),
            });
        }
    };
    let head = run::line(root, &["rev-parse", "HEAD^{commit}"])?;
    let Ok(merge_base) = run::line(root, &["merge-base", &head, &resolved]) else {
        let advice = fetch_advice(root, requested)?;
        return Err(Failure {
            message: format!("Cannot find a merge base between HEAD and \"{requested}\". {advice}"),
        });
    };
    Ok(Comparison {
        requested_base_ref: requested.to_string(),
        resolved_base_sha: resolved,
        merge_base_sha: merge_base,
        head_sha: head,
    })
}

pub fn remotes(root: &Path) -> Result<Vec<String>, Failure> {
    let listed = run::text(root, &["remote"])?;
    Ok(listed
        .lines()
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect())
}

fn fetch_advice(root: &Path, requested: &str) -> Result<String, Failure> {
    let remotes = remotes(root)?;
    let split = requested.split_once('/');
    let named = split.map(|(remote, _)| remote);
    let known = |name: &str| remotes.iter().any(|remote| remote == name);
    let remote = named.filter(|name| known(name)).unwrap_or("origin");
    if !known(remote) {
        return Ok(missing_remote_advice(&remotes, named));
    }
    let branch = match split {
        Some((name, branch)) if name == remote => branch,
        _ => requested,
    };
    let shallow = run::line(root, &["rev-parse", "--is-shallow-repository"])? == "true";
    let unshallow = if shallow { " --unshallow" } else { "" };
    let (remote, branch) = (quoted(remote), quoted(branch));
    Ok(format!("Run `git fetch{unshallow} {remote} {branch}` and retry."))
}

fn missing_remote_advice(remotes: &[String], named: Option<&str>) -> String {
    if remotes.is_empty() {
        return "The repository has no remote to fetch it from: \
                pass a local branch, tag or commit that HEAD shares history with."
            .to_string();
    }
    let wanted = match named {
        Some(name) if name != "origin" => format!("\"{name}\" or \"origin\""),
        _ => "\"origin\"".to_string(),
    };
    let listed = remotes.join(", ");
    format!("No remote is named {wanted} (remotes: {listed}). Fetch the branch from one and retry.")
}

fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
