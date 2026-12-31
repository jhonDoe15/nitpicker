//! What git says the files of a repository are.
use super::{has_marker, is_run_file};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRUBBED_VARIABLES: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
];
const NOT_A_REPOSITORY: [&str; 3] = [
    "not a git repository",
    "gitfile does not point to a valid repository",
    "invalid gitfile format",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Link,
    Submodule,
    /// Changed or untracked: the disk says what it is.
    Checked,
}

/// The answer of git, or none when the folder is not in a repository after all.
fn git(folder: &Path, args: &[&str], accepted: &[i32]) -> Result<Option<Vec<u8>>, String> {
    let mut command = Command::new("git");
    for variable in SCRUBBED_VARIABLES {
        command.env_remove(variable);
    }
    command.env("LC_ALL", "C").current_dir(folder);
    command
        .args(["-c", "core.excludesFile=", "-c", "safe.directory=*"])
        .args(args);
    let Output { status, stdout, stderr } = command
        .output()
        .map_err(|problem| format!("cannot run git in {}: {problem}", folder.display()))?;
    if status.code().is_some_and(|code| accepted.contains(&code)) {
        return Ok(Some(stdout));
    }
    let problem = String::from_utf8_lossy(&stderr);
    let lowered = problem.to_lowercase();
    if NOT_A_REPOSITORY.iter().any(|known| lowered.contains(known)) {
        return Ok(None);
    }
    let name = args.first().copied().unwrap_or_default();
    Err(format!(
        "git {name} failed in {} ({status}): {}",
        folder.display(),
        problem.trim()
    ))
}

fn entries(output: &[u8]) -> impl Iterator<Item = String> {
    output
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| String::from_utf8_lossy(entry).into_owned())
}

/// Whether the folder, or one above it up to `top`, is a repository of its own.
fn is_nested(top: &Path, folder: &str, known: &mut FxHashMap<String, bool>) -> bool {
    if folder.is_empty() {
        return false;
    }
    if let Some(answer) = known.get(folder) {
        return *answer;
    }
    let above = folder.rsplit_once('/').map_or("", |(above, _)| above);
    let answer = is_nested(top, above, known) || has_marker(&top.join(folder));
    known.insert(folder.to_string(), answer);
    answer
}

/// The files of one repository, without those of its submodules: what is staged, changed or untracked.
fn own_files(folder: &Path, pathspecs: &[String]) -> Result<Option<Vec<(String, Kind)>>, String> {
    let ask = |command: &[&str]| {
        let mut args = command.to_vec();
        args.extend(pathspecs.iter().map(String::as_str));
        git(folder, &args, &[0])
    };
    let Some(staged) = ask(&["ls-files", "-z", "--stage", "--"])? else {
        return Ok(None);
    };
    let mut kinds: FxHashMap<String, Kind> = FxHashMap::default();
    for entry in entries(&staged) {
        let Some((stage, file)) = entry.split_once('\t') else {
            continue;
        };
        let kind = match stage.split(' ').next() {
            Some("120000") => Kind::Link,
            Some("160000") => Kind::Submodule,
            _ => Kind::File,
        };
        kinds.entry(file.to_string()).or_insert(kind);
    }
    let changed = ask(&["ls-files", "-z", "--modified", "--others", "--exclude-standard", "--"])?;
    for file in entries(&changed.unwrap_or_default()) {
        kinds.insert(file, Kind::Checked);
    }
    let mut nested = FxHashMap::default();
    kinds.retain(|file, _| {
        let above = file.rsplit_once('/').map_or("", |(above, _)| above);
        !(file.ends_with('/') || is_nested(folder, above, &mut nested))
    });
    Ok(Some(kinds.into_iter().collect()))
}

fn submodules(folder: &Path) -> Result<Vec<PathBuf>, String> {
    if !folder.join(".gitmodules").exists() {
        return Ok(Vec::new());
    }
    let args = [
        "config",
        "--file",
        ".gitmodules",
        "--null",
        "--get-regexp",
        r"^submodule\..*\.path$",
    ];
    let listed = git(folder, &args, &[0, 1])?.unwrap_or_default();
    let paths = entries(&listed).filter_map(|entry| entry.split_once('\n').map(|(_, path)| folder.join(path)));
    Ok(paths.filter(|path| has_marker(path)).collect())
}

/// The path of `folder` below `top`, with `/` and a final slash; empty for `top` itself.
fn prefix_of(top: &Path, folder: &Path) -> String {
    let below = folder.strip_prefix(top).unwrap_or(Path::new(""));
    let segments = below.components().map(|segment| segment.as_os_str().to_string_lossy());
    segments.map(|segment| format!("{segment}/")).collect()
}

fn is_present(top: &Path, file: &str, kind: Kind) -> Result<bool, String> {
    match kind {
        Kind::File => Ok(true),
        Kind::Link | Kind::Submodule => Ok(false),
        Kind::Checked => match std::fs::symlink_metadata(top.join(file)) {
            Ok(metadata) => Ok(metadata.is_file()),
            Err(problem)
                if matches!(
                    problem.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(false)
            }
            Err(problem) => Err(format!("cannot look at {file}: {problem}")),
        },
    }
}

/// The files below `directory`, relative to it; none when git says `top` is no repository.
pub fn files(top: &Path, directory: &Path) -> Result<Option<Vec<String>>, String> {
    let scope = prefix_of(top, directory);
    let pathspecs: Vec<String> = (!scope.is_empty())
        .then(|| format!(":(literal){scope}"))
        .into_iter()
        .collect();
    let mut pending = vec![(top.to_path_buf(), String::new(), pathspecs)];
    let mut seen = FxHashSet::default();
    let mut files = Vec::new();
    let mut at = 0;
    while at < pending.len() {
        let (folder, prefix, pathspecs) = pending[at].clone();
        at += 1;
        let Some(own) = own_files(&folder, &pathspecs)? else {
            if at == 1 {
                return Ok(None);
            }
            continue;
        };
        for (file, kind) in own {
            let file = format!("{prefix}{file}");
            if let Some(below) = file.strip_prefix(&scope)
                && !is_run_file(&file)
                && is_present(top, &file, kind)?
                && seen.insert(file.clone())
            {
                files.push(below.to_string());
            }
        }
        for module in submodules(&folder)? {
            let prefix = prefix_of(top, &module);
            pending.push((module, prefix, Vec::new()));
        }
    }
    Ok(Some(files))
}
