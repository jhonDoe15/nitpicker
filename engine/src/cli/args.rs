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
        Args {
            command,
            rest: args.iter().cloned().collect(),
        }
    }

    pub fn next(&mut self) -> Option<String> {
        self.rest.pop_front()
    }

    /// The value after `flag`.
    pub fn value(&mut self, flag: &str) -> String {
        self.rest
            .pop_front()
            .unwrap_or_else(|| fail(&format!("{}: {flag} needs a value", self.command)))
    }

    pub fn number<T: FromStr>(&mut self, flag: &str) -> T {
        let value = self.value(flag);
        value
            .parse()
            .unwrap_or_else(|_| fail(&format!("{}: {flag} needs a number, not {value:?}", self.command)))
    }

    /// The paths a flag names: the lines of the file it names, or, when no such file exists, the value itself split
    /// at newlines and like a class path (`:`, `;` on Windows).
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
        fail(&format!(
            "{}: unknown argument {argument} (`nitpicker-engine {} --help` lists the flags)",
            self.command, self.command
        ))
    }

    pub fn required<T>(&self, value: Option<T>, flag: &str) -> T {
        value.unwrap_or_else(|| fail(&format!("{}: {flag} is required", self.command)))
    }
}

/// The paths a value names: the lines of the file it names, or, when no such file exists, the value itself split at
/// newlines and like a class path (`:`, `;` on Windows), so a drive letter in a listed entry stays part of it.
pub fn path_list(value: String) -> Vec<std::path::PathBuf> {
    let lines: Vec<String> = match std::fs::read_to_string(&value) {
        Ok(listed) => listed.lines().map(String::from).collect(),
        Err(_) => value
            .lines()
            .flat_map(std::env::split_paths)
            .map(|entry| entry.display().to_string())
            .collect(),
    };
    lines
        .iter()
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
        .map(std::path::PathBuf::from)
        .collect()
}

/// The project-relative files the list at `path` names, one on each line, with `/` between their folders.
pub fn listed_files(path: &str) -> Vec<String> {
    let text = read(path);
    let written = text.lines().filter(|line| !line.trim().is_empty());
    written.map(|line| line.replace('\\', "/")).collect()
}

/// The three flags of a command that reads a project's listed files into one output.
#[derive(Default)]
pub struct ProjectFlags {
    out: Option<String>,
    project: Option<String>,
    files: Option<String>,
}

/// What those flags name.
pub struct ProjectFiles {
    pub out: String,
    pub project: String,
    /// The file that lists the files to read.
    pub files: String,
}

impl ProjectFlags {
    /// Reads the value of `argument` when it is one of the three.
    pub fn take(&mut self, arguments: &mut Args, argument: &str) -> bool {
        let slot = match argument {
            "--out" => &mut self.out,
            "--project" => &mut self.project,
            "--files" => &mut self.files,
            _ => return false,
        };
        *slot = Some(arguments.value(argument));
        true
    }

    pub fn required(self, arguments: &Args) -> ProjectFiles {
        ProjectFiles {
            out: arguments.required(self.out, "--out"),
            project: arguments.required(self.project, "--project"),
            files: arguments.required(self.files, "--files"),
        }
    }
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
    read(path)
        .lines()
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// A value one line of a request holds.
pub fn json<T: for<'d> serde::Deserialize<'d>>(command: &str, line: &str) -> T {
    serde_json::from_str(line).unwrap_or_else(|problem| fail(&format!("{command}: {problem} in {line}")))
}

pub fn write(path: &str, text: &str) {
    crate::engine::cancel::before_write();
    std::fs::write(path, text).unwrap_or_else(|problem| fail(&format!("cannot write {path}: {problem}")));
}

/// Where a command writes: the file `--out` names, or stdout.
pub fn sink(out: Option<&str>) -> Sink {
    crate::engine::cancel::before_write();
    let inner: Box<dyn Write> = match out {
        Some(path) => Box::new(
            std::fs::File::create(path).unwrap_or_else(|problem| fail(&format!("cannot write {path}: {problem}"))),
        ),
        None => Box::new(std::io::stdout().lock()),
    };
    Sink(std::io::BufWriter::new(inner))
}

/// The output of a command. The last lines are written when it is dropped, and a failure then fails the command: a
/// plain `BufWriter` would hide it, and the run would look complete.
pub struct Sink(std::io::BufWriter<Box<dyn Write>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.flush()
                .unwrap_or_else(|problem| fail(&format!("cannot write: {problem}")));
        }
    }
}

/// Writes `text` to the file `--out` names, or prints it.
pub fn emit(out: Option<&str>, text: &str) {
    match out {
        Some(path) => write(path, text),
        None => println!("{text}"),
    }
}

#[cfg(test)]
mod tests {
    use super::path_list;
    use std::path::PathBuf;

    #[test]
    fn a_listed_drive_letter_entry_stays_whole() {
        let folder = std::env::temp_dir().join(format!("nitpicker-path-list-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let list = folder.join("classpath.txt");
        std::fs::write(&list, "C:\\Users\\me\\.m2\\x.jar\r\n/lib/y.jar\n\n").expect("list");
        let entries = path_list(list.to_string_lossy().into_owned());
        std::fs::remove_dir_all(&folder).expect("cleanup");
        let expected = vec![PathBuf::from("C:\\Users\\me\\.m2\\x.jar"), PathBuf::from("/lib/y.jar")];
        assert_eq!(entries, expected);
    }

    #[test]
    fn a_written_list_splits_at_the_platform_separator() {
        let joined = std::env::join_paths(["a.jar", "b"])
            .expect("join")
            .into_string()
            .expect("text");
        let expected = vec![PathBuf::from("a.jar"), PathBuf::from("b"), PathBuf::from("c.jar")];
        assert_eq!(path_list(format!("{joined}\nc.jar")), expected);
    }

    #[cfg(windows)]
    #[test]
    fn a_written_windows_list_keeps_drive_letters() {
        let expected = vec![PathBuf::from("C:\\a.jar"), PathBuf::from("D:\\b")];
        assert_eq!(path_list("C:\\a.jar;D:\\b".to_string()), expected);
    }

    #[cfg(unix)]
    #[test]
    fn a_written_unix_list_splits_at_colons() {
        assert_eq!(
            path_list("/a.jar:/b".to_string()),
            vec![PathBuf::from("/a.jar"), PathBuf::from("/b")]
        );
    }
}
