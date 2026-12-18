//! The pipe to the API server: MessagePack tuples `[kind, method, payload]` with a JSON or binary payload.
use std::collections::HashMap;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use super::shared::Shared;

const REQUEST: u8 = 1;
const RESPONSE: u8 = 4;
const ERROR: u8 = 5;
const GOGC_NAME: &str = "GOGC";
const GOGC_DEFAULT: &str = "50";

fn collector_setting(current: Option<std::ffi::OsString>) -> Option<(&'static str, &'static str)> {
    current.is_none().then_some((GOGC_NAME, GOGC_DEFAULT))
}

/// What the questions of one method cost: how many, the time waited on them and the bytes of their answers.
#[derive(Default)]
pub struct MethodTotals {
    pub questions: u64,
    pub waited: Duration,
    pub received: u64,
}

/// The pipe of a compiler this channel alone asks, or a compiler that other calls ask at the same time.
enum Link {
    Own { child: Child, input: BufWriter<ChildStdin>, output: BufReader<ChildStdout> },
    Shared(Arc<Shared>),
}

pub struct Channel {
    link: Link,
    pub requests: u64,
    /// Exchanges the engine waited on: a batch of questions written together counts once.
    pub round_trips: u64,
    pub sent: u64,
    pub received: u64,
    pub waited: Duration,
    pub by_method: HashMap<String, MethodTotals>,
    /// Whether an exchange failed part way, so questions and answers may no longer pair up.
    broken: bool,
}

impl Channel {
    pub fn start(executable: &Path, directory: &Path) -> std::io::Result<Channel> {
        let mut command = Command::new(executable);
        if let Some((name, value)) = collector_setting(std::env::var_os(GOGC_NAME)) {
            command.env(name, value);
        }
        let mut child = command
            .arg("--api")
            .arg("--cwd")
            .arg(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let input = BufWriter::with_capacity(1 << 16, child.stdin.take().expect("stdin"));
        let output = BufReader::with_capacity(1 << 16, child.stdout.take().expect("stdout"));
        Ok(Channel::on(Link::Own { child, input, output }))
    }

    /// A compiler that answers the questions of several calls at once, each on a channel of its own.
    pub fn start_shared(executable: &Path, directory: &Path) -> std::io::Result<Channel> {
        let shared = Shared::start(executable, directory, collector_setting(std::env::var_os(GOGC_NAME)))?;
        Ok(Channel::on(Link::Shared(shared)))
    }

    fn on(link: Link) -> Channel {
        Channel { link, requests: 0, round_trips: 0, sent: 0, received: 0, waited: Duration::ZERO, by_method: HashMap::new(), broken: false }
    }

    /// Another channel to the same compiler, with counts of its own, when the compiler takes several callers.
    pub fn another(&self) -> Option<Channel> {
        match &self.link {
            Link::Shared(shared) => Some(Channel::on(Link::Shared(Arc::clone(shared)))),
            Link::Own { .. } => None,
        }
    }

    /// The compiler's own record of the snapshots its callers use, when several calls share it.
    pub fn shared(&self) -> Option<&Shared> {
        match &self.link {
            Link::Shared(shared) => Some(shared),
            Link::Own { .. } => None,
        }
    }

    pub fn process_id(&self) -> u32 {
        match &self.link {
            Link::Own { child, .. } => child.id(),
            Link::Shared(shared) => shared.process_id(),
        }
    }

    /// Marks the server as no longer fit for more questions, for a failure the channel itself cannot see.
    pub fn mark_broken(&mut self) {
        self.broken = true;
    }

    /// Whether the server still runs and every question so far got its answer, so it can take more.
    pub fn is_usable(&mut self) -> bool {
        !self.broken
            && match &mut self.link {
                Link::Own { child, .. } => matches!(child.try_wait(), Ok(None)),
                Link::Shared(shared) => shared.is_open(),
            }
    }

    pub fn request(&mut self, method: &str, payload: &[u8]) -> Result<Vec<u8>, String> {
        let started = Instant::now();
        let answer = self.exchange(method, payload).map_err(|error| {
            self.broken = true;
            format!("{method}: {error}")
        })?;
        self.requests += 1;
        self.round_trips += 1;
        self.sent += payload.len() as u64;
        let spent = started.elapsed();
        self.waited += spent;
        self.tally(method, 1, spent, if answer.0 == RESPONSE { answer.1.len() as u64 } else { 0 });
        match answer {
            (RESPONSE, body) => {
                self.received += body.len() as u64;
                Ok(body)
            }
            (ERROR, body) => Err(format!("{method}: {}", String::from_utf8_lossy(&body))),
            (kind, _) => Err(format!("{method}: unexpected message kind {kind}")),
        }
    }

    /// Many questions of one method, written while the answers are read, so the server never waits for the
    /// next question. The answers come in the order of the questions.
    pub fn request_many(&mut self, method: &str, payloads: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, String> {
        let started = Instant::now();
        let answers = match &mut self.link {
            Link::Own { child, input, output } => own_many(method, payloads, (child, input, output)),
            Link::Shared(shared) => shared_answers(shared, method, &payloads.iter().map(Vec::as_slice).collect::<Vec<_>>()),
        }
        .map_err(|error| {
            self.broken = true;
            format!("{method}: {error}")
        })?;
        self.requests += payloads.len() as u64;
        self.round_trips += 1;
        self.sent += payloads.iter().map(|payload| payload.len() as u64).sum::<u64>();
        let spent = started.elapsed();
        self.waited += spent;
        let received = answers.iter().filter(|(kind, _)| *kind == RESPONSE).map(|(_, body)| body.len() as u64).sum();
        self.tally(method, payloads.len() as u64, spent, received);
        answers
            .into_iter()
            .map(|answer| match answer {
                (RESPONSE, body) => {
                    self.received += body.len() as u64;
                    Ok(body)
                }
                (ERROR, body) => Err(format!("{method}: {}", String::from_utf8_lossy(&body))),
                (kind, _) => Err(format!("{method}: unexpected message kind {kind}")),
            })
            .collect()
    }

    fn tally(&mut self, method: &str, questions: u64, waited: Duration, received: u64) {
        if !self.by_method.contains_key(method) {
            self.by_method.insert(method.to_string(), MethodTotals::default());
        }
        let Some(totals) = self.by_method.get_mut(method) else { return };
        totals.questions += questions;
        totals.waited += waited;
        totals.received += received;
    }

    fn exchange(&mut self, method: &str, payload: &[u8]) -> std::io::Result<(u8, Vec<u8>)> {
        match &mut self.link {
            Link::Own { input, output, .. } => {
                write_request(input, method, payload)?;
                input.flush()?;
                read_answer(output)
            }
            Link::Shared(shared) => shared_answers(shared, method, &[payload]).map(|mut answers| answers.remove(0)),
        }
    }
}

type OwnPipe<'a> = (&'a mut Child, &'a mut BufWriter<ChildStdin>, &'a mut BufReader<ChildStdout>);

fn own_many(method: &str, payloads: &[Vec<u8>], (child, input, output): OwnPipe) -> std::io::Result<Vec<(u8, Vec<u8>)>> {
    std::thread::scope(|scope| {
        let writer = scope.spawn(move || -> std::io::Result<()> {
            for payload in payloads {
                write_request(input, method, payload)?;
            }
            input.flush()
        });
        let answers: std::io::Result<Vec<(u8, Vec<u8>)>> = payloads.iter().map(|_| read_answer(output)).collect();
        if answers.is_err() {
            let _ = child.kill();
        }
        let written = writer.join().unwrap_or_else(|_| Err(std::io::Error::other("the writer stopped")));
        written.and(answers)
    })
}

/// The answers of questions on a shared compiler, as the pipe of a compiler of the channel's own reads them.
fn shared_answers(shared: &Shared, method: &str, payloads: &[&[u8]]) -> std::io::Result<Vec<(u8, Vec<u8>)>> {
    let receivers = shared.ask(method, payloads)?;
    receivers
        .into_iter()
        .map(|receiver| match receiver.recv() {
            Ok(Ok(body)) => Ok((RESPONSE, body)),
            Ok(Err(message)) => Ok((ERROR, message.into_bytes())),
            Err(_) => Err(std::io::Error::other("the compiler stopped answering")),
        })
        .collect()
}

/// One line per method, the costliest first: method, questions, milliseconds waited, bytes received.
fn method_lines(by_method: &HashMap<String, MethodTotals>) -> Vec<String> {
    let mut methods: Vec<(&String, &MethodTotals)> = by_method.iter().collect();
    methods.sort_by(|left, right| right.1.waited.cmp(&left.1.waited).then_with(|| left.0.cmp(right.0)));
    methods.into_iter().map(|(method, totals)| format!("{method}\t{}\t{}\t{}", totals.questions, totals.waited.as_millis(), totals.received)).collect()
}

fn write_request(input: &mut impl Write, method: &str, payload: &[u8]) -> std::io::Result<()> {
    input.write_all(&[0x93, REQUEST])?;
    write_bin(input, method.as_bytes())?;
    write_bin(input, payload)
}

fn read_answer(output: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    output.read_exact(&mut head)?;
    let kind = if head[1] == 0xcc {
        let mut byte = [0u8; 1];
        output.read_exact(&mut byte)?;
        byte[0]
    } else {
        head[1]
    };
    read_bin(output)?;
    Ok((kind, read_bin(output)?))
}

impl Drop for Channel {
    fn drop(&mut self) {
        if crate::engine::settings::debugging("trace") {
            let mut error = std::io::stderr();
            for line in method_lines(&self.by_method) {
                let _ = writeln!(error, "compiler questions\t{line}");
            }
        }
        if let Link::Own { child, .. } = &mut self.link {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn write_bin(out: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    let length = bytes.len();
    if length < 0x100 {
        out.write_all(&[0xc4, length as u8])?;
    } else if length < 0x10000 {
        out.write_all(&[0xc5, (length >> 8) as u8, length as u8])?;
    } else {
        out.write_all(&[0xc6])?;
        out.write_all(&(length as u32).to_be_bytes())?;
    }
    out.write_all(bytes)
}

fn read_bin(input: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut marker = [0u8; 1];
    input.read_exact(&mut marker)?;
    let length = match marker[0] {
        0xc4 => {
            let mut size = [0u8; 1];
            input.read_exact(&mut size)?;
            size[0] as usize
        }
        0xc5 => {
            let mut size = [0u8; 2];
            input.read_exact(&mut size)?;
            u16::from_be_bytes(size) as usize
        }
        0xc6 => {
            let mut size = [0u8; 4];
            input.read_exact(&mut size)?;
            u32::from_be_bytes(size) as usize
        }
        other => return Err(std::io::Error::other(format!("expected binary data, got 0x{other:x}"))),
    };
    let mut bytes = vec![0u8; length];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_methods_that_cost_most_first() {
        let mut by_method = HashMap::new();
        by_method.insert("cheap".to_string(), MethodTotals { questions: 9, waited: Duration::from_millis(2), received: 10 });
        by_method.insert("dear".to_string(), MethodTotals { questions: 1, waited: Duration::from_millis(30), received: 5 });
        assert_eq!(method_lines(&by_method), ["dear\t1\t30\t5", "cheap\t9\t2\t10"]);
    }

    #[test]
    fn sets_a_collector_target_unless_the_caller_chose_one() {
        assert_eq!(collector_setting(None), Some(("GOGC", "50")));
        assert_eq!(collector_setting(Some("200".into())), None);
        assert_eq!(collector_setting(Some("".into())), None);
    }
}
