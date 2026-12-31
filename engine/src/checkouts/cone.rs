use crate::git_changes::run::{self, Failure};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

fn parents_of(folder: &str) -> Vec<String> {
    let parts: Vec<&str> = folder.split('/').collect();
    (1..parts.len()).map(|end| parts[..end].join("/")).collect()
}

fn below(folder: &str, above: &str) -> bool {
    folder.strip_prefix(above).is_some_and(|rest| rest.starts_with('/'))
}

pub fn patterns(cone: &[String]) -> String {
    let leaves: BTreeSet<&str> = cone
        .iter()
        .filter(|folder| !cone.iter().any(|other| below(folder, other)))
        .map(String::as_str)
        .collect();
    let mut folders: Vec<String> = leaves.iter().flat_map(|leaf| parents_of(leaf)).collect();
    folders.extend(leaves.iter().map(|leaf| leaf.to_string()));
    folders.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    folders.dedup();
    let lines: String = folders
        .iter()
        .map(|folder| match leaves.contains(folder.as_str()) {
            true => format!("/{folder}/\n"),
            false => format!("/{folder}/\n!/{folder}/*/\n"),
        })
        .collect();
    format!("/*\n!/*/\n{lines}")
}

fn links_in(folder: &Path, recursive: bool, links: &mut BTreeSet<PathBuf>) -> std::io::Result<()> {
    let mut pending = vec![folder.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                links.insert(entry.path());
            } else if recursive && kind.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    Ok(())
}

fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(resolved.pop()),
            other => resolved.push(other),
        }
    }
    resolved
}

fn at_commit(root: &Path, commit: &str, file: &str) -> Result<bool, Failure> {
    let listed = run::text(root, &["--literal-pathspecs", "ls-tree", commit, "--", file])?;
    Ok(!listed.is_empty())
}

pub fn breaks_links(root: &Path, commit: &str, cone: &[String]) -> Result<bool, Failure> {
    let unread = |problem: std::io::Error| Failure {
        message: problem.to_string(),
    };
    let parents: BTreeSet<String> = cone.iter().flat_map(|folder| parents_of(folder)).collect();
    let mut links = BTreeSet::new();
    links_in(root, false, &mut links).map_err(unread)?;
    for folder in &parents {
        links_in(&root.join(folder), false, &mut links).map_err(unread)?;
    }
    for folder in cone {
        links_in(&root.join(folder), true, &mut links).map_err(unread)?;
    }
    let in_cone = |folder: &str| cone.iter().any(|one| folder == one || below(folder, one));
    for link in links {
        let target = fs::read_link(&link).map_err(unread)?;
        let resolved = lexical(&link.parent().unwrap_or(root).join(target));
        let Ok(inside) = resolved.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<_> = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect();
        let inside = parts.join("/");
        if inside.is_empty() || (parents.contains(&inside) && !in_cone(&inside)) {
            return Ok(true);
        }
        match fs::symlink_metadata(&resolved) {
            Ok(_) => {}
            Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => {
                if at_commit(root, commit, &inside)? {
                    return Ok(true);
                }
            }
            Err(problem) => return Err(unread(problem)),
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::patterns;

    #[test]
    fn a_cone_lists_its_parents_and_only_its_outermost_folders() {
        let cone: Vec<String> = ["a/b/c", "a/b/c/d", "e"].map(String::from).to_vec();
        assert_eq!(
            patterns(&cone),
            "/*\n!/*/\n/a/\n!/a/*/\n/a/b/\n!/a/b/*/\n/a/b/c/\n/e/\n"
        );
    }
}
