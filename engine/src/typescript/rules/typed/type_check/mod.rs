//! The type check of the project a lint call opens, on the compilers that lint it. Types are what both cost: a checker
//! that has checked the files answers nearly every question of the rules from what it kept, so the check beside the
//! rules costs a small part of a check in a program of its own.
//!
//! The two configs differ in their roots: the check also opens the project's root files, whose own diagnostics the
//! caller drops. `alike` says whether the files both programs hold mean the same in both. The sessions check their
//! shares without waiting for that answer, and before their first rule: a rule's question can meet an error first, and
//! the check then no longer reports it in its place. When the programs are not alike, the check opens its own.
mod alike;

use super::types::Types;
use crate::typescript::typed::serve::{self, Answer};
use crate::typescript::typed::typecheck::{self, Call, Found};
use crate::typescript::types::server::{Project, Server};
use alike::Facts;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
use tsrs_ast::Diagnostic;
use tsrs_checker::Checker;
use tsrs_compiler::{Program, sort_and_deduplicate_diagnostics};
use tsrs_core::P;
use tsrs_core::context::{CheckerLifetime, Context, with_checker_lifetime};

/// Neighbouring files go to one session, as they do when it lints, because they share most of their types.
const FILES_AT_ONCE: usize = 32;

/// The status of a check that broke on a lint session. No compiler of the caller's own runs in its place.
const CHECK_FAILED: i32 = 1;

/// A type check job as `typescript-typed-serve` takes it.
#[derive(Deserialize)]
struct Job {
    args: Vec<String>,
}

/// What each checked file gives away, by its name.
type ByFile = FxHashMap<String, Found>;

/// The files whose types a session's checker knows, by the compiler's names.
pub type Checked = FxHashSet<String>;

pub struct TypeCheck {
    arguments: Vec<String>,
    call: Call,
    out: String,
    is_answered: AtomicBool,
    /// Set when the check opens a program of its own, so the sessions stop checking.
    is_apart: AtomicBool,
}

/// The files one session checks before it lints. Which ones follows from the number of sessions alone, so a run gives
/// the same answer every time.
pub struct Share<'c> {
    check: &'c TypeCheck,
    index: usize,
    count: usize,
    /// Only the first session says what its program holds.
    facts: Option<Sender<Facts>>,
    found: Sender<Result<ByFile, String>>,
}

/// What the sessions send. A session that does not open drops its end.
pub struct Shared {
    facts: Receiver<Facts>,
    found: Receiver<Result<ByFile, String>>,
}

fn values(diagnostics: &[P<Diagnostic>]) -> Result<Vec<Value>, String> {
    if diagnostics.is_empty() {
        return Ok(Vec::new());
    }
    let sorted = sort_and_deduplicate_diagnostics(diagnostics);
    let text = tsrs_core::json::marshal(&tsrs_api::diagnostics::diagnostic_responses(&sorted))?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

impl Share<'_> {
    /// Checks the share on the session's own checker, and says which files it holds; `None` when that left the session
    /// unusable.
    pub fn check(mut self, types: &mut Types) -> Option<Checked> {
        let session = &mut types.session;
        if let Some(facts) = self.facts.take()
            && let Some(told) = alike::facts(session)
        {
            let _ = facts.send(told);
        }
        let files = self.check.call.reported_of(&session.files);
        let declares = typecheck::emits_declarations(&session.project);
        let found = session
            .server
            .lent(|program, checker| self.found(program, checker, &files, declares));
        let Some(found) = found else {
            return Some(Checked::default());
        };
        let checked = found.is_ok().then(|| self.files(&files).cloned().collect());
        let _ = self.found.send(found.and_then(|found| found));
        checked
    }

    /// The files of this share among all that the check reports on.
    fn files<'f>(&self, files: &'f [String]) -> impl Iterator<Item = &'f String> + use<'f> {
        let runs = files.chunks(FILES_AT_ONCE).skip(self.index);
        runs.step_by(self.count).flatten()
    }

    fn found(
        &self,
        program: &'static Program,
        checker: &mut Checker,
        files: &[String],
        declares: bool,
    ) -> Result<ByFile, String> {
        let context = with_checker_lifetime(&Context::background(), CheckerLifetime::API);
        let mut sources = Vec::new();
        for name in self.files(files) {
            let file = program.get_source_file(name);
            sources.push((name, file.ok_or_else(|| format!("{name} is not in the program"))?));
        }
        let mut found = ByFile::default();
        for (name, file) in &sources {
            if self.check.is_apart.load(Ordering::Relaxed) {
                return Ok(found);
            }
            let semantic = values(&program.get_semantic_diagnostics_with_checker(&context, checker, *file))?;
            let declarations = Vec::new();
            found.insert((*name).clone(), Found { semantic, declarations });
        }
        if declares {
            for (name, file) in sources {
                let declarations = program.get_declaration_diagnostics_with_checker(&context, checker, file);
                found.entry(name.clone()).or_default().declarations = values(&declarations)?;
            }
        }
        Ok(found)
    }
}

/// The check's program, open beside the sessions' ones.
struct Opened {
    server: Server,
    project: Project,
    files: Vec<String>,
    /// The files whose diagnostics the caller can keep.
    reported: Vec<String>,
    /// The files of the program that no session holds.
    extra: FxHashSet<String>,
}

impl TypeCheck {
    /// Reads the job file: one line, as the run's typed server takes it.
    pub fn read(job: &str, out: String) -> Result<TypeCheck, String> {
        let text = std::fs::read_to_string(job).map_err(|error| format!("{job}: {error}"))?;
        let Job { args } = serde_json::from_str(&text).map_err(|error| format!("{job}: {error}"))?;
        Ok(TypeCheck {
            call: typecheck::parse(&args)?,
            arguments: args,
            out,
            is_answered: AtomicBool::new(false),
            is_apart: AtomicBool::new(false),
        })
    }

    /// One share for each of `count` sessions, and the end that hears of them.
    pub fn shares(&self, count: usize) -> (Vec<Share<'_>>, Shared) {
        let ((facts, told), (found, heard)) = (channel(), channel());
        let mut facts = Some(facts);
        let shares = (0..count).map(|index| Share {
            check: self,
            index,
            count,
            facts: facts.take(),
            found: found.clone(),
        });
        let shares = shares.collect();
        let shared = Shared {
            facts: told,
            found: heard,
        };
        (shares, shared)
    }

    fn opened(&self, shared: &Shared) -> Result<Opened, String> {
        let told = shared.facts.recv();
        let facts = told.map_err(|_| "no session of the linked compiler opened the lint project")?;
        if self.call.reported.is_none() || self.call.ambient.is_some() {
            return Err("the check narrows or widens its program".to_string());
        }
        let (mut server, _) = serve::server_for(&self.call.compiler, &self.call.project, &mut None)?;
        let project = server.open(&self.call.project)?;
        let files = server.source_file_names(&project)?;
        let extra = alike::extra_files(&mut server, (&project, &files), &facts)?;
        let is_context = match &self.call.scoped {
            Some(scoped) => alike::holds_roots(&facts, &server.root_files_of(scoped)?),
            None => false,
        };
        let extra: FxHashSet<String> = extra.into_iter().collect();
        let mut reported = self.call.reported_of(&files);
        if is_context {
            reported.retain(|file| !extra.contains(file));
        }
        Ok(Opened {
            server,
            project,
            files,
            reported,
            extra,
        })
    }

    fn joined(&self, opened: Opened, shared: &Shared) -> Result<Value, String> {
        let Opened {
            mut server,
            project,
            files,
            reported,
            extra,
        } = opened;
        let mut by_file = ByFile::default();
        for found in &shared.found {
            by_file.extend(found?);
        }
        let mut all = Found::default();
        for name in reported {
            let Found { semantic, declarations } = if extra.contains(&name) {
                typecheck::found(&mut server, &project, Some(std::slice::from_ref(&name)))?
            } else {
                let found = by_file.remove(&name);
                found.ok_or_else(|| format!("no compiler checked {name}"))?
            };
            all.semantic.extend(semantic);
            all.declarations.extend(declarations);
        }
        self.call.answered(&mut server, project, &files, all)
    }

    /// Answers beside the sessions: from their shares, or from a program of its own.
    pub fn answer(&self, shared: Shared) {
        let started = Instant::now();
        let opened = self.opened(&shared);
        let answer = match opened {
            Ok(opened) => match self.joined(opened, &shared) {
                Ok(result) => typecheck::finished(result, started),
                Err(error) => Answer::failed(CHECK_FAILED, format!("the type check beside lint failed: {error}")),
            },
            Err(reason) => {
                self.is_apart.store(true, Ordering::Relaxed);
                drop(shared);
                self.apart(&reason)
            }
        };
        self.write(&answer);
    }

    fn apart(&self, reason: &str) -> Answer {
        eprintln!("the type check opens a program of its own: {reason}");
        typecheck::answer(&self.arguments, &mut None)
    }

    fn write(&self, answer: &Answer) {
        self.is_answered.store(true, Ordering::Relaxed);
        eprintln!("{}", answer.stderr);
        let text = serde_json::to_string(answer).expect("json");
        crate::cli::args::emit(Some(&self.out), &text);
    }

    /// Answers when the lint had no file for a compiler, or left them to another process.
    pub fn finish(&self) {
        if !self.is_answered.load(Ordering::Relaxed) {
            self.write(&self.apart("no compiler of this call linted a file"));
        }
    }
}
