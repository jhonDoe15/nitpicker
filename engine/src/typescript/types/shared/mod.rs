//! One compiler that answers the questions of several calls at once. The compiler's JSON-RPC mode (`--api --async`)
//! takes a question with an id while it still works on others and answers each when it is done, so every call holds
//! its own channel on the same process and waits only for its own answers.
mod base64;
pub mod changes;
pub mod snapshots;

use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SILENCE_LIMIT: Duration = Duration::from_secs(600);

/// A question's answer as the channel reads it: the JSON of the result, the bytes of a binary one, or the error.
pub type Reply = Result<Vec<u8>, String>;

/// The questions still waiting for an answer, by id, and whether answers still come.
struct Waiting {
    open: bool,
    calls: HashMap<u64, (bool, Sender<Reply>)>,
}

pub struct Shared {
    child: Mutex<Child>,
    input: Mutex<BufWriter<ChildStdin>>,
    waiting: Arc<Mutex<Waiting>>,
    next: AtomicU64,
    heard: Arc<Mutex<Instant>>,
    silence_limit: Duration,
    pub snapshots: snapshots::Snapshots,
    pub changes: changes::Changes,
}

#[derive(Deserialize)]
struct Message<'a> {
    id: Option<u64>,
    #[serde(borrow)]
    result: Option<&'a RawValue>,
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Binary {
    data: String,
}

impl Shared {
    pub fn start(executable: &Path, directory: &Path, collector: Option<(&str, &str)>) -> std::io::Result<Arc<Shared>> {
        Shared::start_within(SILENCE_LIMIT, executable, directory, collector)
    }

    fn start_within(silence_limit: Duration, executable: &Path, directory: &Path, collector: Option<(&str, &str)>) -> std::io::Result<Arc<Shared>> {
        let mut command = Command::new(executable);
        if let Some((name, value)) = collector {
            command.env(name, value);
        }
        let mut child = command.args(["--api", "--async", "--cwd"]).arg(directory).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
        let input = BufWriter::with_capacity(1 << 16, child.stdin.take().expect("stdin"));
        let output = BufReader::with_capacity(1 << 16, child.stdout.take().expect("stdout"));
        let waiting = Arc::new(Mutex::new(Waiting { open: true, calls: HashMap::new() }));
        let reader = Arc::clone(&waiting);
        let heard = Arc::new(Mutex::new(Instant::now()));
        let hearing = Arc::clone(&heard);
        std::thread::spawn(move || read_answers(output, &reader, &hearing));
        let shared = Shared { child: Mutex::new(child), input: Mutex::new(input), waiting, next: AtomicU64::new(1), heard, silence_limit, snapshots: snapshots::Snapshots::default(), changes: changes::Changes::default() };
        Ok(Arc::new(shared))
    }

    /// Whether the compiler still runs and still answers.
    pub fn is_open(&self) -> bool {
        let running = self.child.lock().map(|mut child| matches!(child.try_wait(), Ok(None))).unwrap_or(false);
        running && self.waiting.lock().map(|waiting| waiting.open).unwrap_or(false)
    }

    pub fn process_id(&self) -> u32 {
        self.child.lock().map(|child| child.id()).unwrap_or(0)
    }

    /// Writes the questions, each with an id of its own, and hands back where their answers arrive, in their order.
    pub fn ask(&self, method: &str, payloads: &[&[u8]]) -> std::io::Result<Vec<Receiver<Reply>>> {
        let binary = method == "getSourceFile";
        let mut receivers = Vec::with_capacity(payloads.len());
        let mut ids = Vec::with_capacity(payloads.len());
        {
            let mut waiting = self.waiting.lock().map_err(|_| std::io::Error::other("the compiler's answers stopped"))?;
            if !waiting.open {
                return Err(std::io::Error::other("the compiler no longer answers"));
            }
            for _ in payloads {
                let (sender, receiver) = channel();
                let id = self.next.fetch_add(1, Ordering::Relaxed);
                waiting.calls.insert(id, (binary, sender));
                ids.push(id);
                receivers.push(receiver);
            }
        }
        let written = self.write(method, &ids, payloads);
        if written.is_err() {
            if let Ok(mut waiting) = self.waiting.lock() {
                ids.iter().for_each(|id| drop(waiting.calls.remove(id)));
            }
        }
        written.map(|()| receivers)
    }

    pub fn wait(&self, receiver: &Receiver<Reply>) -> std::io::Result<Reply> {
        let asked = Instant::now();
        loop {
            let heard = self.heard.lock().map(|at| *at).unwrap_or(asked).max(asked);
            let left = self.silence_limit.saturating_sub(heard.elapsed());
            if left.is_zero() {
                if let Ok(mut child) = self.child.lock() {
                    let _ = child.kill();
                }
                return Err(std::io::Error::other(format!("the compiler has not answered for {} seconds", self.silence_limit.as_secs_f64())));
            }
            match receiver.recv_timeout(left) {
                Ok(reply) => return Ok(reply),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(std::io::Error::other("the compiler stopped answering")),
            }
        }
    }

    fn write(&self, method: &str, ids: &[u64], payloads: &[&[u8]]) -> std::io::Result<()> {
        let mut input = self.input.lock().map_err(|_| std::io::Error::other("the compiler's input stopped"))?;
        for (id, payload) in ids.iter().zip(payloads) {
            let params = if payload.is_empty() { b"null".as_slice() } else { payload };
            let mut body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":").into_bytes();
            serde_json::to_writer(&mut body, method).map_err(std::io::Error::other)?;
            body.extend_from_slice(b",\"params\":");
            body.extend_from_slice(params);
            body.push(b'}');
            write!(input, "Content-Length: {}\r\n\r\n", body.len())?;
            input.write_all(&body)?;
        }
        input.flush()
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        if let Ok(child) = self.child.get_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn read_answers(mut output: BufReader<ChildStdout>, waiting: &Mutex<Waiting>, heard: &Mutex<Instant>) {
    while let Ok(Some(body)) = read_frame(&mut output) {
        if let Ok(mut heard) = heard.lock() {
            *heard = Instant::now();
        }
        let Ok(message) = serde_json::from_slice::<Message>(&body) else { break };
        let Some(id) = message.id else { continue };
        let Some((binary, sender)) = waiting.lock().ok().and_then(|mut waiting| waiting.calls.remove(&id)) else { continue };
        let _ = sender.send(reply(&message, binary));
    }
    if let Ok(mut waiting) = waiting.lock() {
        waiting.open = false;
        for (_, (_, sender)) in waiting.calls.drain() {
            let _ = sender.send(Err("the compiler stopped answering".to_string()));
        }
    }
}

fn reply(message: &Message, binary: bool) -> Reply {
    if let Some(error) = &message.error {
        return Err(error["message"].as_str().map_or_else(|| error.to_string(), String::from));
    }
    let Some(result) = message.result.filter(|result| result.get() != "null") else {
        return Ok(Vec::new());
    };
    if !binary {
        return Ok(result.get().as_bytes().to_vec());
    }
    let encoded: Binary = serde_json::from_str(result.get()).map_err(|error| format!("binary answer: {error}"))?;
    base64::decoded(&encoded.data)
}

/// One message: `Content-Length` headers, a blank line and the body. None when the output ended.
fn read_frame(output: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if output.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((_, value)) = line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let length = length.ok_or_else(|| std::io::Error::other("a message without Content-Length"))?;
    let mut body = vec![0u8; length];
    output.read_exact(&mut body)?;
    Ok(Some(body))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
