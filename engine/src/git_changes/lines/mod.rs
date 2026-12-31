mod align;
mod blobs;
mod edited;
mod parse;

use super::changes::{RENAME_DETECTION, RENAME_LIMIT_SETTING, normalized};
use super::run::{self, Failure};
use crate::source_text::Language;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const DIFF_ALGORITHM: &str = "--diff-algorithm=patience";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub path: String,
    #[serde(default)]
    pub base_path: Option<String>,
    #[serde(default)]
    pub inferred_moves: Vec<(String, String)>,
}

pub struct Range<'a> {
    pub root: &'a Path,
    pub merge_base: &'a str,
    pub head: &'a str,
}

#[derive(Default, Serialize)]
pub struct Sources {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
}

#[derive(Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub added: bool,
    pub ranges: Vec<(usize, usize)>,
    pub inserted: Vec<(usize, usize)>,
    pub deletions: Vec<usize>,
    pub hunks: Vec<(usize, usize, usize, usize)>,
    pub carried: Vec<(usize, usize)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Sources>,
}

fn repository_path(path: &str) -> String {
    let path = normalized(path);
    let path = path.strip_suffix('/').unwrap_or(&path);
    if path == "." { String::new() } else { path.to_string() }
}

fn joined(folder: &str, name: &str) -> String {
    match folder {
        "" => name.to_string(),
        _ => format!("{folder}/{name}"),
    }
}

pub fn read(range: &Range, project: &Project) -> Result<Vec<ChangedFile>, Failure> {
    let head_project = normalized(&project.path);
    let head_project = head_project.strip_suffix('/').unwrap_or(&head_project);
    let base_path = project.base_path.as_deref().unwrap_or(&project.path);
    let between = format!("{}...{}", range.merge_base, range.head);
    let mut args = vec![
        "-c",
        "core.quotePath=false",
        "-c",
        RENAME_LIMIT_SETTING,
        "--literal-pathspecs",
        "diff",
    ];
    args.extend([
        "--unified=0",
        DIFF_ALGORITHM,
        RENAME_DETECTION,
        "--no-color",
        "--no-ext-diff",
    ]);
    args.extend([between.as_str(), "--", project.path.as_str()]);
    if base_path != project.path {
        args.push(base_path);
    }
    let output = run::text(range.root, &args)?;
    let sections = parse::sections(&parse::inside(&output, head_project)?)?;
    let wanted: Vec<(String, String)> = sections
        .iter()
        .filter(|section| is_alignable(section))
        .map(|section| {
            let base = section.base_path.as_deref().unwrap_or_default();
            (
                format!("{}:{base}", range.merge_base),
                format!("{}:{}", range.head, section.path),
            )
        })
        .collect();
    let texts = blobs::texts(range.root, wanted.iter().flat_map(|(base, head)| [base, head]));
    let mut alignable = wanted.iter();
    let mut changed = Vec::with_capacity(sections.len());
    for section in sections {
        let sources = match is_alignable(&section) {
            true => alignable.next().map(|(base, head)| sources_of(&texts, base, head)),
            false => None,
        };
        insert(&mut changed, file(section, sources, head_project)?);
    }
    for (base_file, head_file) in &project.inferred_moves {
        let base = format!(
            "{}:{}",
            range.merge_base,
            joined(&repository_path(base_path), base_file)
        );
        let head = format!("{}:{}", range.head, joined(&repository_path(head_project), head_file));
        let moved = moved_file(range.root, &base, &head)?;
        changed.retain(|entry| entry.path != *head_file);
        for mut entry in moved {
            entry.path.clone_from(head_file);
            insert(&mut changed, entry);
        }
    }
    Ok(changed)
}

fn insert(changed: &mut Vec<ChangedFile>, entry: ChangedFile) {
    match changed.iter_mut().find(|known| known.path == entry.path) {
        Some(known) => *known = entry,
        None => changed.push(entry),
    }
}

fn sources_of(texts: &HashMap<String, String>, base: &str, head: &str) -> Sources {
    Sources {
        base: texts.get(base).cloned(),
        head: texts.get(head).cloned(),
    }
}

fn moved_file(root: &Path, base: &str, head: &str) -> Result<Vec<ChangedFile>, Failure> {
    let mut args = vec!["-c", "core.quotePath=false", "diff", "--unified=0", DIFF_ALGORITHM];
    args.extend(["--no-color", "--no-ext-diff", base, head]);
    let sections = parse::sections(&run::text(root, &args)?)?;
    let sides = [base.to_string(), head.to_string()];
    let texts = blobs::texts(root, sides.iter());
    let files = sections
        .into_iter()
        .map(|section| file(section, Some(sources_of(&texts, base, head)), "."));
    files.collect()
}

fn is_alignable(section: &parse::Section) -> bool {
    !section.added && section.base_path.is_some() && !section.hunks.is_empty() && Language::of(&section.path).is_some()
}

fn relative(path: &str, project: &str) -> Result<String, Failure> {
    let path = normalized(path);
    if project == "." || project.is_empty() {
        return Ok(path.into_owned());
    }
    let inside = path.strip_prefix(project).and_then(|rest| rest.strip_prefix('/'));
    inside.map(String::from).ok_or_else(|| Failure {
        message: format!("Git returned path outside project root: {path}"),
    })
}

fn file(section: parse::Section, sources: Option<Sources>, project: &str) -> Result<ChangedFile, Failure> {
    let language = Language::of(&section.path);
    let aligned = language.and_then(|language| align::hunks(&section.hunks, language, sources.as_ref()?));
    let kept = |line: &usize| aligned.as_ref().is_none_or(|found| found.changed.contains(line));
    let head_lines = section
        .hunks
        .iter()
        .flat_map(|hunk| hunk.head.start..hunk.head.start + hunk.head.count);
    let ranges = ranges(head_lines.filter(kept));
    let inserted = self::ranges(edited::inserted(&section.hunks).into_iter().filter(kept));
    let deletions = section
        .hunks
        .iter()
        .filter(|hunk| hunk.head.count == 0)
        .map(|hunk| hunk.head.start)
        .collect();
    let tuples = section
        .hunks
        .iter()
        .map(|hunk| (hunk.base.start, hunk.base.count, hunk.head.start, hunk.head.count))
        .collect();
    Ok(ChangedFile {
        path: relative(&section.path, project)?,
        added: section.added,
        ranges,
        inserted,
        deletions,
        hunks: tuples,
        sources: aligned.is_some().then_some(sources).flatten(),
        carried: aligned.map(|found| found.carried).unwrap_or_default(),
    })
}

fn ranges(lines: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for line in lines {
        match found.last_mut() {
            Some(last) if last.1 + 1 == line => last.1 = line,
            _ => found.push((line, line)),
        }
    }
    found
}
