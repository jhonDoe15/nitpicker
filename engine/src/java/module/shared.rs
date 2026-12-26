//! One visit for the source families of a module request that read the same parse: the `java` families (one lens
//! each: its files, rules, settings and class path) and `java-structure`. Each file is outlined once for every lens
//! that needs a project, and parsed for every lens's rules and the structure collector, unless the outline pass kept
//! it. Each lens keeps its own project, so its findings are those of its own call.
use crate::cli::java::Call;
use crate::engine::encoding::Charset;
use crate::engine::runner::kept::{KeptFiles, Room};
use crate::engine::runner::{self, Checked, RunResult};
use crate::engine::source::SourceFile;
use crate::engine::stop::{self, Stop};
use crate::engine::{FileRule, Language, Project, guard};
use crate::java::Java;
use crate::java::structure::{self, Described};
use crate::java::types::project::JavaProject;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::time::Instant;

/// A file of the visit: the path it is read from, where it sits in each lens, and in the structure list.
struct Entry {
    path: PathBuf,
    lenses: Vec<(usize, usize)>,
    structure: Option<usize>,
}

/// A `java` family: its call, the rule ids it selects, its files, and when it started and how long listing took.
pub struct JavaLens {
    pub call: Call,
    pub only: Option<Vec<String>>,
    pub files: Vec<PathBuf>,
    pub started: Instant,
    pub listed: Duration,
}

struct Lens<'a> {
    call: &'a JavaLens,
    rules: Vec<Box<dyn FileRule>>,
    project: Box<Project>,
}

pub struct Answers {
    pub java: Vec<Result<RunResult, Stop>>,
    /// What each structure file gave, or the first stop in the order of the files, which its own call stops at.
    pub structure: Option<Result<Vec<Described>, Stop>>,
}

/// What a lens or the structure collector got from one file: a stop there ends that family alone.
type Answer<T> = Result<T, Stop>;

/// The rules a lens selects, and whether one of them needs the project.
type Selected = (Vec<Box<dyn FileRule>>, bool);

/// A file's outline, and the parsed file when it is kept.
type Outlined = (SourceFile, Option<(PathBuf, Arc<SourceFile>)>);

/// Where the rules get a parsed file from.
struct Parses<'a> {
    kept: &'a KeptFiles,
    encoding: Option<Charset>,
}

impl Parses<'_> {
    fn of(&self, path: &PathBuf) -> Option<Arc<SourceFile>> {
        self.kept
            .get(path)
            .or_else(|| runner::parse_in(path, &Java, self.encoding).map(Arc::new))
    }
}

/// Runs the lenses of `calls`, which read their files in `encoding`, and the structure call when given (it reads
/// files as UTF-8, so only with no `encoding`).
pub fn visit(calls: &[&JavaLens], structure: Option<&structure::Call>, encoding: Option<Charset>) -> Answers {
    let started = Instant::now();
    crate::engine::request::cache::keep_at_least(calls.len());
    let entries = entries(calls, structure);
    let mut lenses: Vec<Result<Selected, Stop>> = calls
        .iter()
        .map(|call| {
            stop::family(|| {
                let rules = runner::rules_of(&Java, &call.call.options, call.only.as_deref());
                let needed = rules.iter().any(|rule| rule.needs_project());
                (rules, needed)
            })
        })
        .collect();
    let (outlined, kept) = outlines(&entries, calls, &lenses);
    let outline_ms = started.elapsed().as_secs_f64() * 1e3;
    let mut positions: Vec<Vec<Option<usize>>> = calls.iter().map(|call| vec![None; call.files.len()]).collect();
    for (at, entry) in entries.iter().enumerate() {
        for (lens, position) in &entry.lenses {
            positions[*lens][*position] = Some(at);
        }
    }
    let built: Vec<Result<Lens, Stop>> = lenses
        .drain(..)
        .zip(calls)
        .zip(&positions)
        .map(|((made, call), positions)| {
            let (rules, needed) = made?;
            stop::family(|| {
                let outlines: Vec<SourceFile> = if needed {
                    positions.iter().filter_map(|at| outlined[(*at)?].clone()).collect()
                } else {
                    Vec::new()
                };
                let mut project = Java.project(&outlines, &call.call.options, needed);
                if let Some(project) = project.downcast_mut::<JavaProject>() {
                    project.kept = kept.clone();
                }
                rules.iter().for_each(|rule| rule.prepare(project.as_ref()));
                Lens { call, rules, project }
            })
        })
        .collect();
    drop(outlined);
    let project_ms = started.elapsed().as_secs_f64() * 1e3 - outline_ms;
    let visited: Vec<(
        Vec<(usize, usize, Answer<Option<Checked>>)>,
        Option<(usize, Answer<Described>)>,
    )> = entries
        .par_iter()
        .map(|entry| visit_entry(entry, &built, structure, &Parses { kept: &kept, encoding }))
        .collect();
    let mut per_lens: Vec<Vec<Answer<Option<Checked>>>> = calls
        .iter()
        .map(|call| (0..call.files.len()).map(|_| Ok(None)).collect())
        .collect();
    let mut described: Vec<Option<Answer<Described>>> =
        structure.map_or_else(Vec::new, |call| (0..call.files.len()).map(|_| None).collect());
    for (checked, found) in visited {
        for (lens, position, answer) in checked {
            per_lens[lens][position] = answer;
        }
        if let Some((position, answer)) = found {
            described[position] = Some(answer);
        }
    }
    let java = built
        .into_iter()
        .zip(per_lens)
        .map(|(lens, checked)| {
            let lens = lens?;
            let checked: Vec<Checked> = checked
                .into_iter()
                .collect::<Result<Vec<_>, Stop>>()?
                .into_iter()
                .flatten()
                .collect();
            stop::family(|| runner::assemble(checked, &lens.rules, lens.project.as_ref(), lens.call.call.min_tokens))
        })
        .collect();
    eprintln!(
        "java-module: {} files, each outlined once and parsed once for {} lenses{}; outline {outline_ms:.0} ms, projects {project_ms:.0} ms, rules {:.0} ms",
        entries.len(),
        calls.len(),
        if structure.is_some() { " and the structure" } else { "" },
        started.elapsed().as_secs_f64() * 1e3 - outline_ms - project_ms
    );
    let structure = structure.map(|_| {
        described
            .into_iter()
            .map(|found| found.expect("each structure file visited"))
            .collect()
    });
    Answers { java, structure }
}

/// The outline of each file some lens needs a project for, and the parsed files that fit in memory until the rules run.
fn outlines(
    entries: &[Entry],
    calls: &[&JavaLens],
    lenses: &[Result<Selected, Stop>],
) -> (Vec<Option<SourceFile>>, Arc<KeptFiles>) {
    let room = Room::default();
    let read: Vec<Option<Outlined>> = entries
        .par_iter()
        .map(|entry| {
            if !entry
                .lenses
                .iter()
                .any(|(lens, _)| matches!(lenses[*lens], Ok((_, true))))
            {
                return None;
            }
            let options = &calls[entry.lenses[0].0].call.options;
            let (outline, file) = runner::outline_and_file(&entry.path, &Java, options)?;
            Some((outline, room.keep(file).map(|file| (entry.path.clone(), file))))
        })
        .collect();
    let kept = read.iter().flatten().filter_map(|(_, file)| file.clone()).collect();
    let outlined = read.into_iter().map(|read| Some(read?.0)).collect();
    (outlined, Arc::new(kept))
}

/// The files of every lens and of the structure list, once each: a lens's file by its path as written, and a
/// structure file with the lens file it is when both name the same absolute path.
fn entries(calls: &[&JavaLens], structure: Option<&structure::Call>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut by_path: HashMap<&PathBuf, usize> = HashMap::new();
    for (lens, call) in calls.iter().enumerate() {
        for (position, path) in call.files.iter().enumerate() {
            let at = *by_path.entry(path).or_insert_with(|| {
                entries.push(Entry {
                    path: path.clone(),
                    lenses: Vec::new(),
                    structure: None,
                });
                entries.len() - 1
            });
            entries[at].lenses.push((lens, position));
        }
    }
    let Some(structure) = structure else { return entries };
    let absolute: HashMap<PathBuf, usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(at, entry)| Some((std::path::absolute(&entry.path).ok()?, at)))
        .collect();
    for (position, (path, _)) in structure.files.iter().enumerate() {
        match absolute.get(path).filter(|at| entries[**at].structure.is_none()) {
            Some(at) => entries[*at].structure = Some(position),
            None => entries.push(Entry {
                path: path.clone(),
                lenses: Vec::new(),
                structure: Some(position),
            }),
        }
    }
    entries
}

/// Parses one file once and gives it to each lens that lists it and to the structure collector. A file the parse
/// fails on gets what each one's own call gives it.
fn visit_entry(
    entry: &Entry,
    lenses: &[Result<Lens, Stop>],
    structure: Option<&structure::Call>,
    reading: &Parses,
) -> (
    Vec<(usize, usize, Answer<Option<Checked>>)>,
    Option<(usize, Answer<Described>)>,
) {
    let shown = entry.path.to_string_lossy();
    let parsed = if entry.lenses.is_empty() {
        Ok(None)
    } else {
        guard::file("rules", &shown, || reading.of(&entry.path))
    };
    let checked = entry
        .lenses
        .iter()
        .filter_map(|(lens, position)| {
            let built = lenses[*lens].as_ref().ok()?;
            let answer = match &parsed {
                Err(_) => Ok(Some(runner::lost(&shown))),
                Ok(None) => Ok(None),
                Ok(Some(file)) => stop::family(|| {
                    let checked = || {
                        runner::check(
                            file,
                            &Java,
                            &built.rules,
                            built.project.as_ref(),
                            built.call.call.min_tokens,
                        )
                    };
                    Some(guard::file("rules", &shown, checked).unwrap_or_else(|_| runner::lost(&shown)))
                }),
            };
            Some((*lens, *position, answer))
        })
        .collect();
    let described = structure.zip(entry.structure).map(|(call, position)| {
        let (path, relative) = &call.files[position];
        let answer = stop::family(|| match &parsed {
            Ok(Some(file)) => structure::describe(file, relative),
            _ => structure::read(path, relative),
        });
        (position, answer)
    });
    (checked, described)
}
