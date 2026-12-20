//! `typescript-typed-serve` runs each call on a thread of its own as soon as it arrives. All of them ask the same
//! compiler, so answers come in the order the calls finish; the caller bounds how many it sends at once.
use super::idle::{Quiet, grace};
use super::{Answer, Kept, SHARING, answer_numbered, compiler_of, job_of, server_for};
use std::io::{BufRead, Write};
use std::sync::Mutex;

/// Answers calls read from standard input, one JSON line each (`{"id": 1, "args": [...]}`), with one JSON line each
/// (`{"status": 0, "stderr": "...", "id": 1}`), until the input ends.
pub fn serve(input: impl BufRead, output: impl Write + Send) -> std::io::Result<()> {
    let output = Mutex::new(output);
    let shared = Mutex::new(None);
    let quiet = Quiet::default();
    std::thread::scope(|scope| {
        let _watching = quiet.watching();
        if let Some(grace) = grace() {
            let (quiet, shared) = (&quiet, &shared);
            scope.spawn(move || quiet.watch(grace, || release_idle(shared)));
        }
        for line in input.lines() {
            let line = line?;
            let (output, shared) = (&output, &shared);
            let call = quiet.begin();
            scope.spawn(move || {
                SHARING.with(|sharing| sharing.set(true));
                let (answer, kept) = served(&line, shared);
                if let Ok(mut output) = output.lock() {
                    let written = writeln!(output, "{}", serde_json::to_string(&answer).expect("json")).and_then(|()| output.flush());
                    drop(written);
                }
                drop((answer, kept));
                crate::release_freed_memory();
                drop(call);
            });
        }
        Ok(())
    })
}

/// Closes the project the run's compiler still holds when no call uses it.
fn release_idle(shared: &Mutex<Option<Kept>>) {
    let idle = shared.lock().ok().and_then(|current| current.as_ref().and_then(|kept| kept.server.joined_if_idle()));
    if let Some(mut server) = idle {
        let closed = server.close_idle();
        if crate::engine::settings::debugging("trace") {
            eprintln!("typed server: let go of the last project: {closed:?}");
        }
    }
}

fn identity(kept: Option<&Kept>) -> Option<(std::path::PathBuf, u32)> {
    kept.map(|kept| (kept.compiler.clone(), kept.server.channel.process_id()))
}

/// The run's compiler, started for the job's compiler and tsconfig when there is none or it stopped. Later calls
/// wait only for the start, not for the job.
fn current(shared: &Mutex<Option<Kept>>, job: &super::Job) -> Option<Kept> {
    let mut current = shared.lock().ok()?;
    let usable = current.as_mut().is_some_and(|kept| kept.server.channel.is_usable());
    let stopped = if usable { None } else { current.take() };
    if current.is_none() {
        if let Some((compiler, project)) = compiler_of(job) {
            let mut none = None;
            if let Ok((server, version)) = server_for(&compiler, &project, &mut none) {
                *current = Some(Kept::new(&compiler, version, server));
            }
        }
    }
    let another = current.as_ref().and_then(Kept::another);
    drop(current);
    drop(stopped);
    another
}

/// Answers one call on its own server of the run's compiler, and hands back that server to drop once the answer is
/// written. A call that ends on another compiler (it named another one, or the run's stopped) makes that one the run's
/// compiler; a call that left the compiler unfit, as a type check that failed part way does, retires it.
fn served(line: &str, shared: &Mutex<Option<Kept>>) -> (Answer, Option<Kept>) {
    let job = match job_of(line) {
        Ok(job) => job,
        Err(refused) => return (refused, None),
    };
    let mut kept = current(shared, &job);
    let started = identity(kept.as_ref());
    let answer = answer_numbered(job, &mut kept);
    if identity(kept.as_ref()) != started {
        let next = kept.take().map(Kept::idle);
        let replaced = shared.lock().ok().filter(|current| identity(current.as_ref()) == started).map(|mut current| std::mem::replace(&mut *current, next));
        drop(replaced);
    }
    (answer, kept)
}
