//! The argument reader every subcommand uses: an unknown flag, a missing value or a file that cannot be read stops
//! the run with `nitpicker-engine: <problem>` on stderr and exit status 2, never a panic.
use std::io::Write;
use std::str::FromStr;

pub struct Args {
    command: &'static str,
    rest: std::collections::VecDeque<String>,
}

impl Args {
    pub fn new(command: &'static str, args: &[String]) -> Args {
        Args { command, rest: args.iter().cloned().collect() }
    }

    pub fn next(&mut self) -> Option<String> {
        self.rest.pop_front()
    }

    /// The value after `flag`.
    pub fn value(&mut self, flag: &str) -> String {
        self.rest.pop_front().unwrap_or_else(|| fail(&format!("{}: {flag} needs a value", self.command)))
    }

    pub fn number<T: FromStr>(&mut self, flag: &str) -> T {
        let value = self.value(flag);
        value.parse().unwrap_or_else(|_| fail(&format!("{}: {flag} needs a number, not {value:?}", self.command)))
    }

    /// The paths a flag names: the lines of the file it names, or, when no such file exists, the value itself split
    /// at newlines and `:`.
    pub fn paths(&mut self, flag: &str) -> Vec<std::path::PathBuf> {
        path_list(self.value(flag))
    }

    /// An argument that is not a flag, for commands that take folders or files as they are.
    pub fn positional(&self, argument: String) -> String {
        if argument.starts_with("--") {
            self.unknown(&argument);
        }
        argument
    }

    pub fn unknown(&self, argument: &str) -> ! {
        fail(&format!("{}: unknown argument {argument} (`nitpicker-engine {} --help` lists the flags)", self.command, self.command))
    }

    pub fn required<T>(&self, value: Option<T>, flag: &str) -> T {
        value.unwrap_or_else(|| fail(&format!("{}: {flag} is required", self.command)))
    }
}

/// The paths a value names: the lines of the file it names, or, when no such file exists, the value itself split at
/// newlines and `:`.
pub fn path_list(value: String) -> Vec<std::path::PathBuf> {
    let listed = std::fs::read_to_string(&value).unwrap_or(value);
    listed.split(['\n', ':']).map(str::trim).filter(|entry| !entry.is_empty()).map(std::path::PathBuf::from).collect()
}

/// Exit status of a finished run.
pub const DONE: i32 = 0;
/// Exit status of `test-rules` when an example fails, and of `tree` when the file does not parse.
pub const CHECK_FAILED: i32 = 1;
/// Exit status of a usage or input error: unknown flag or rule, missing value, unreadable or unwritable file.
pub const USAGE: i32 = 2;
/// Exit status when the engine hands the whole work back to the tool it replaces, or the compiler's types are not
/// available; the caller runs that tool instead.
pub const HANDED_BACK: i32 = 3;

pub fn fail(problem: &str) -> ! {
    crate::engine::stop::stop(USAGE, &format!("nitpicker-engine: {problem}"))
}

pub fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|problem| fail(&format!("cannot read {path}: {problem}")))
}

pub fn read_bytes(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|problem| fail(&format!("cannot read {path}: {problem}")))
}

/// The non-empty lines of a list file.
pub fn lines(path: &str) -> Vec<String> {
    read(path).lines().filter(|line| !line.is_empty()).map(String::from).collect()
}

pub fn write(path: &str, text: &str) {
    std::fs::write(path, text).unwrap_or_else(|problem| fail(&format!("cannot write {path}: {problem}")));
}

/// Where a command writes: the file `--out` names, or stdout.
pub fn sink(out: Option<&str>) -> Box<dyn Write> {
    match out {
        Some(path) => Box::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap_or_else(|problem| fail(&format!("cannot write {path}: {problem}"))))),
        None => Box::new(std::io::BufWriter::new(std::io::stdout().lock())),
    }
}

/// Writes `text` to the file `--out` names, or prints it.
pub fn emit(out: Option<&str>, text: &str) {
    match out {
        Some(path) => write(path, text),
        None => println!("{text}"),
    }
}
