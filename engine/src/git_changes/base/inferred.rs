use super::comparison::remotes;
use crate::git_changes::run::{self, Failure};
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static COMMIT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\A[0-9a-f]{7,40}\z").expect("regex"));
static HEAD_SYNTAX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A(?:HEAD|@)(?:\z|[~^@{])|@\{").expect("regex"));

const CI_TARGET_VARIABLES: [&str; 6] = [
    "CHANGE_TARGET",
    "GITHUB_BASE_REF",
    "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
    "SYSTEM_PULLREQUEST_TARGETBRANCH",
    "BITBUCKET_PR_DESTINATION_BRANCH",
    "BUILDKITE_PULL_REQUEST_BASE_BRANCH",
];
const BRANCHES: &str = "refs/heads/";
const DEFAULT_BRANCHES: [&str; 2] = ["main", "master"];
const NO_BASE_OPTIONS: &str = "Pass --base <ref>, set \"base\" in nitpicker.config.json, \
                               or run nitpicker --all to check the whole project.";
const NO_COMMITS: &str = "This repository has no commits yet. Commit your files, then run nitpicker --all, \
                          or compare later changes against that commit.";
const NO_COMMITS_FOR_HOOK: &str = "No base could be determined: the repository has no commit yet. \
                                   Make the first commit without the hook (git commit --no-verify), \
                                   or pass --base <ref>.";

pub struct Request<'a> {
    pub explicit: Option<&'a str>,
    pub configured: Option<&'a str>,
    pub environment: &'a HashMap<String, String>,
    pub staged: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub base_ref: String,
    pub source: &'static str,
}

fn chosen(base_ref: impl Into<String>, source: &'static str) -> Choice {
    Choice {
        base_ref: base_ref.into(),
        source,
    }
}

fn failure(message: impl Into<String>) -> Failure {
    Failure {
        message: message.into(),
    }
}

fn commit_of(root: &Path, name: &str) -> Option<String> {
    let commit = format!("{name}^{{commit}}");
    run::line(root, &["rev-parse", "--verify", "--quiet", &commit]).ok()
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.filter(|text| !text.is_empty())
}

pub fn choose(root: &Path, request: &Request) -> Result<Choice, Failure> {
    if commit_of(root, "HEAD").is_none() {
        return Err(failure(if request.staged {
            NO_COMMITS_FOR_HOOK
        } else {
            NO_COMMITS
        }));
    }
    if let Some(explicit) = filled(request.explicit) {
        return Ok(chosen(explicit, "argument"));
    }
    let target = CI_TARGET_VARIABLES
        .iter()
        .filter_map(|name| filled(request.environment.get(*name).map(String::as_str)))
        .map(|target| target.strip_prefix(BRANCHES).unwrap_or(target))
        .find(|target| !target.is_empty());
    if let Some(target) = target {
        let remote = if target.starts_with("origin/") { "" } else { "origin/" };
        return Ok(chosen(format!("{remote}{target}"), "ci"));
    }
    if let Some(configured) = filled(request.configured) {
        return Ok(chosen(not_checked_out(root, configured)?, "config"));
    }
    inferred(root, request.staged)
}

fn inferred(root: &Path, staged: bool) -> Result<Choice, Failure> {
    let remotes = remotes(root)?;
    let branch = current_branch(root);
    let on_default = default_branch_at_head(root, branch.as_deref());
    let found = match nearest(root, &remotes, branch.as_deref()) {
        Some(found) => Some(found),
        None => local_branch(root, on_default)?,
    };
    match found {
        Some(found) => Ok(found),
        None if staged => Ok(chosen("HEAD", "staged, no remote base")),
        None => Err(no_base(&remotes, on_default)),
    }
}

fn remote_name(remotes: &[String]) -> &'static str {
    match remotes.iter().any(|remote| remote == "upstream") {
        true => "upstream",
        false => "origin",
    }
}

fn remote_base(root: &Path, remotes: &[String]) -> Option<Choice> {
    let head = format!("refs/remotes/{}/HEAD", remote_name(remotes));
    let symbolic = run::line(root, &["symbolic-ref", "--quiet", &head]).ok();
    if let Some(found) = symbolic.as_deref().and_then(|name| name.strip_prefix("refs/remotes/")) {
        return Some(chosen(found, "remote-head"));
    }
    ["origin/main", "origin/master"]
        .into_iter()
        .find(|name| commit_of(root, &format!("refs/remotes/{name}")).is_some())
        .map(|name| chosen(name, "fallback"))
}

fn upstream_base(root: &Path, branch: &str) -> Option<Choice> {
    let merged = run::line(root, &["config", "--get", &format!("branch.{branch}.merge")]).ok()?;
    if merged == format!("{BRANCHES}{branch}") {
        return None;
    }
    let tracked = format!("{branch}@{{upstream}}");
    let upstream = run::line(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", &tracked]).ok()?;
    (!upstream.is_empty()).then(|| chosen(upstream, "upstream"))
}

fn nearest(root: &Path, remotes: &[String], branch: Option<&str>) -> Option<Choice> {
    let integration = format!("{}/integration", remote_name(remotes));
    let found = commit_of(root, &format!("refs/remotes/{integration}")).is_some();
    let mut choices: Vec<Choice> = [
        remote_base(root, remotes),
        found.then(|| chosen(integration, "integration")),
        branch.and_then(|branch| upstream_base(root, branch)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if choices.len() > 1 {
        choices.sort_by_cached_key(|choice| distance(root, &choice.base_ref));
    }
    choices.into_iter().next()
}

fn distance(root: &Path, base: &str) -> (u64, u64) {
    let range = format!("HEAD...{base}");
    let counts = run::line(root, &["rev-list", "--left-right", "--count", &range]).unwrap_or_default();
    let mut words = counts.split_whitespace().map(|word| word.parse::<u64>().ok());
    match (words.next().flatten(), words.next().flatten(), words.next()) {
        (Some(ahead), Some(behind), None) => (ahead, behind),
        _ => (u64::MAX, u64::MAX),
    }
}

fn current_branch(root: &Path) -> Option<String> {
    let name = run::line(root, &["symbolic-ref", "--quiet", "HEAD"]).ok()?;
    name.strip_prefix(BRANCHES).map(String::from)
}

fn default_branch_at_head(root: &Path, branch: Option<&str>) -> Option<&'static str> {
    if let Some(branch) = branch {
        return DEFAULT_BRANCHES.into_iter().find(|name| *name == branch);
    }
    let head = commit_of(root, "HEAD");
    DEFAULT_BRANCHES
        .into_iter()
        .find(|name| commit_of(root, &format!("{BRANCHES}{name}")) == head)
}

fn local_branch(root: &Path, on_default: Option<&str>) -> Result<Option<Choice>, Failure> {
    if on_default.is_some() {
        return Ok(None);
    }
    let local = DEFAULT_BRANCHES
        .iter()
        .map(|name| format!("{BRANCHES}{name}"))
        .find(|name| commit_of(root, name).is_some());
    let Some(local) = local else {
        return Ok(None);
    };
    let name = run::line(root, &["rev-parse", "--abbrev-ref", &local])?;
    Ok(Some(chosen(name, "local-branch")))
}

fn no_base(remotes: &[String], on_default: Option<&str>) -> Failure {
    let local = on_default.map_or("no local main or master".to_string(), |name| {
        format!("you are on {name}")
    });
    let gap = remote_gap(remotes);
    failure(format!("No base found: {gap}, and {local}. {NO_BASE_OPTIONS}"))
}

fn remote_gap(remotes: &[String]) -> String {
    if remotes.is_empty() {
        return "no remote".to_string();
    }
    if !remotes.iter().any(|remote| remote == "origin" || remote == "upstream") {
        return format!("no origin or upstream remote (remotes: {})", remotes.join(", "));
    }
    let remote = remote_name(remotes);
    format!("no {remote}/HEAD, origin/main or origin/master")
}

fn symbolic_name(root: &Path, name: &str) -> Option<String> {
    run::line(root, &["rev-parse", "--symbolic-full-name", name]).ok()
}

fn follows_head(root: &Path, configured: &str) -> bool {
    if COMMIT_ID.is_match(configured) || HEAD_SYNTAX.is_match(configured) {
        return true;
    }
    let name = symbolic_name(root, configured).filter(|name| !name.is_empty());
    name.is_some() && name == symbolic_name(root, "HEAD")
}

fn not_checked_out(root: &Path, configured: &str) -> Result<String, Failure> {
    let base = commit_of(root, configured);
    if base.is_none() || base != commit_of(root, "HEAD") || !follows_head(root, configured) {
        return Ok(configured.to_string());
    }
    Err(failure(format!(
        "nitpicker.config.json: \"base\" is {configured}, the commit you are on, so the change would be compared \
         with itself. Name a branch such as \"origin/main\", or pass --base <ref>."
    )))
}
