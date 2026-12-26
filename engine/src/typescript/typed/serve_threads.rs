//! `typescript-typed-serve` runs each call on a thread of its own as soon as it arrives, so answers come in the order
//! the calls finish; the caller bounds how many it sends at once. A compiler answers one call at a time: a call takes
//! the idle one, which keeps the files earlier calls parsed, or starts another, and one stays for the next call.
use super::idle::{Quiet, grace};
use super::{Answer, Kept, answer_numbered, job_of};
use std::io::{BufRead, Write};
use std::sync::Mutex;

/// Answers calls read from standard input, one JSON line each (`{"id": 1, "args": [...]}`), with one JSON line each
/// (`{"status": 0, "stderr": "...", "id": 1}`), until the input ends.
pub fn serve(input: impl BufRead, output: impl Write + Send) -> std::io::Result<()> {
    let output = Mutex::new(output);
    let idle = Mutex::new(None);
    let quiet = Quiet::default();
    std::thread::scope(|scope| {
        let _watching = quiet.watching();
        if let Some(grace) = grace() {
            let (quiet, idle) = (&quiet, &idle);
            scope.spawn(move || quiet.watch(grace, || release_idle(idle)));
        }
        for line in input.lines() {
            let line = line?;
            let (output, idle) = (&output, &idle);
            let call = quiet.begin();
            scope.spawn(move || {
                let (answer, kept) = served(&line, idle);
                let spare = keep(idle, kept);
                if let Ok(mut output) = output.lock() {
                    let written = writeln!(output, "{}", serde_json::to_string(&answer).expect("json"))
                        .and_then(|()| output.flush());
                    drop(written);
                }
                drop((answer, spare));
                crate::release_freed_memory();
                drop(call);
            });
        }
        Ok(())
    })
}

/// Closes the project the idle compiler still holds. A call that arrives meanwhile waits for it.
pub(super) fn release_idle(idle: &Mutex<Option<Kept>>) {
    let Ok(mut idle) = idle.lock() else { return };
    let Some(kept) = idle.as_mut() else { return };
    let closed = kept.server.close();
    if crate::engine::settings::debugging("trace") {
        eprintln!("typed server: let go of the last project: {closed:?}");
    }
}

/// Answers one call on the idle compiler, or on one it starts, and hands back the compiler it ended with.
fn served(line: &str, idle: &Mutex<Option<Kept>>) -> (Answer, Option<Kept>) {
    let job = match job_of(line) {
        Ok(job) => job,
        Err(refused) => return (refused, None),
    };
    let mut kept = idle.lock().ok().and_then(|mut idle| idle.take());
    let answer = answer_numbered(job, &mut kept);
    (answer, kept)
}

/// Makes the compiler a call ended with the idle one, unless it is unfit or another is idle already; gives back the
/// one to stop.
pub(super) fn keep(idle: &Mutex<Option<Kept>>, kept: Option<Kept>) -> Option<Kept> {
    let mut kept = kept?;
    if !kept.server.channel.is_usable() {
        return Some(kept);
    }
    let Ok(mut idle) = idle.lock() else { return Some(kept) };
    if idle.is_some() {
        return Some(kept);
    }
    *idle = Some(kept);
    None
}
