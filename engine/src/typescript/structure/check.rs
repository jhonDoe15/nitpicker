//! The structure check as one runner: the limits, the rules over all modules of a project and the checks that need the
//! compiler's types.
use super::limits::parsed::Facts;
use super::project::files::production;
use super::project::links::Links;
use super::typed::reads::{self, FileRead, Reads};
use super::typed::{self, Judged};
use super::{limits, project as modules};
use crate::pass::{Kept, Opened};
use crate::project::exceptions::Exceptions;
use crate::project::rows::Report;
use crate::typescript::runner::{Project, Runner};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

/// Which parts of the check read a file.
#[derive(Default)]
struct Readers {
    limits: bool,
    /// The package of a file that the rules over all modules read, and its place among them.
    module: Option<(usize, String)>,
    typed: bool,
}

/// What the parts read of a file: the outer error of the limits ends the run.
struct Read {
    limits: Option<Result<Result<Facts, String>, String>>,
    module: Option<modules::Module>,
    typed: Option<FileRead>,
}

pub struct Structure {
    project: Arc<Project>,
    links: Arc<Links>,
    exceptions: Arc<Exceptions>,
    modules: modules::Reader,
    judged: JoinHandle<Result<Judged, String>>,
    /// Hands the typed checks what was read of the files. They read them on their own when this is dropped instead.
    reads: Sender<Reads>,
    files: Vec<(String, Readers)>,
    read: Kept<Read>,
}

fn readers(project: &Project) -> Vec<(String, Readers)> {
    let mut files: BTreeMap<&str, Readers> = BTreeMap::new();
    for file in limits::files(project) {
        files.entry(file).or_default().limits = true;
    }
    for (at, (file, package)) in production(project).into_iter().enumerate() {
        files.entry(file).or_default().module.get_or_insert((at, package));
    }
    if typed::is_on(project) {
        for file in project.files.iter().filter(|file| reads::holds_code(file)) {
            files.entry(file).or_default().typed = true;
        }
    }
    files
        .into_iter()
        .map(|(file, readers)| (file.to_string(), readers))
        .collect()
}

pub fn start(project: Project) -> Result<Box<dyn Runner>, String> {
    let project = Arc::new(project);
    let exceptions = Arc::new(project.exceptions()?);
    let links = Links::of(&project.root).map_err(|problem| format!("cannot read the project: {problem}"))?;
    let links = Arc::new(links);
    // The compiler answers slowly, and a thread of the pool that waits for it would keep the others from their work.
    let (reads, handed) = channel();
    let judged = {
        let (project, exceptions) = (project.clone(), exceptions.clone());
        std::thread::spawn(move || typed::rows(&project, &exceptions, || handed.recv().unwrap_or_default()))
    };
    let files = readers(&project);
    Ok(Box::new(Structure {
        modules: modules::Reader::of(&project, &links)?,
        read: Kept::of(files.len()),
        project,
        links,
        exceptions,
        judged,
        reads,
        files,
    }))
}

impl Runner for Structure {
    fn files(&self) -> Vec<PathBuf> {
        let path = |(file, _): &(String, Readers)| self.project.root.join(file);
        self.files.iter().map(path).collect()
    }

    fn read(&self, at: usize, opened: &Opened) {
        let (file, readers) = &self.files[at];
        let limits = readers
            .limits
            .then(|| limits::parsed::read(&self.project, file, opened));
        let module = readers.module.as_ref();
        let module = module.and_then(|(_, package)| self.modules.read((file, package), opened));
        let typed = readers.typed.then(|| reads::read(&self.project, file, opened));
        self.read.keep(at, Read { limits, module, typed });
    }

    fn finish(self: Box<Self>, report: &mut Report) -> Result<(), String> {
        let (mut facts, mut found) = (limits::parsed::Read::new(), BTreeMap::new());
        let mut typed = Vec::new();
        for ((file, readers), read) in self.files.iter().zip(self.read.into_files()) {
            if let Some(limits) = read.limits {
                facts.insert(file, limits?);
            }
            if let (Some((at, _)), Some(module)) = (&readers.module, read.module) {
                found.insert(*at, module);
            }
            typed.extend(read.typed.map(|read| (file.clone(), read)));
        }
        // Fails only when the typed checks ended without asking.
        let _ = self.reads.send(typed.into_iter().collect());
        let (limits, reused) = rayon::join(
            || limits::rows(&self.project, &facts, &self.links, &self.exceptions),
            || modules::rows(&self.modules, found.into_values().collect(), &self.exceptions),
        );
        let limits = limits?;
        let judged = self
            .judged
            .join()
            .unwrap_or_else(|_| Err("the typed checks stopped".to_string()))?;
        let rows = [limits.before, reused?, limits.after, judged.rows].concat();
        rows.into_iter().for_each(|row| report.add(row));
        judged.failures.into_iter().for_each(|row| report.fail(row));
        Ok(())
    }
}
