//! Runs one subcommand of the engine over one hostile file plus an ordinary one, and checks that the run survived.
use super::inputs::Language;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

/// The Java passes the callers run, in one process.
const JAVA_PASSES: &str =
    "Checkstyle,MagicNumber,VisibilityModifier,_XPath,_PmdTree,_JavacLint,_JavacNames,_ErrorProne,_SpotBugs";

/// Exit status with which `cpd`, `java-structure` and `java-design-facts` leave a project to the old tool.
const LEAVE_TO_JVM: i32 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Output {
    Json,
    JsonLines,
    Xml,
}

pub struct Subcommand {
    pub name: &'static str,
    pub language: Language,
    pub output: Output,
    /// The subcommand refuses a whole project it cannot read exactly, with `LEAVE_TO_JVM`, by design.
    pub may_leave: bool,
}

pub const SUBCOMMANDS: &[Subcommand] = &[
    Subcommand {
        name: "typescript-lint",
        language: Language::TypeScript,
        output: Output::Json,
        may_leave: false,
    },
    Subcommand {
        name: "typescript-structure",
        language: Language::TypeScript,
        output: Output::Json,
        may_leave: false,
    },
    Subcommand {
        name: "typescript-reuse",
        language: Language::TypeScript,
        output: Output::JsonLines,
        may_leave: false,
    },
    Subcommand {
        name: "typescript-import-extract",
        language: Language::TypeScript,
        output: Output::JsonLines,
        may_leave: false,
    },
    Subcommand {
        name: "typescript-imports",
        language: Language::TypeScript,
        output: Output::JsonLines,
        may_leave: false,
    },
    Subcommand {
        name: "java",
        language: Language::Java,
        output: Output::Json,
        may_leave: false,
    },
    Subcommand {
        name: "java-structure",
        language: Language::Java,
        output: Output::Json,
        may_leave: true,
    },
    Subcommand {
        name: "java-design-facts",
        language: Language::Java,
        output: Output::Json,
        may_leave: true,
    },
    Subcommand {
        name: "cpd",
        language: Language::Java,
        output: Output::Xml,
        may_leave: true,
    },
];

pub struct Ran {
    pub took: Duration,
    pub status: Option<i32>,
    pub stderr: String,
    pub output: String,
}

/// A fresh directory with the hostile file (`d.ts` or `src/A.java`) and an ordinary one (`ok.ts` or `src/Ok.java`).
pub struct Workspace {
    pub root: PathBuf,
}

impl Workspace {
    pub fn new(tag: &str) -> Workspace {
        let root = std::env::temp_dir().join(format!("nitpicker-engine-hostile-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("directory");
        Workspace { root }
    }

    pub fn hostile(&self, language: Language) -> PathBuf {
        if language == Language::TypeScript {
            self.root.join("d.ts")
        } else {
            self.root.join("src/A.java")
        }
    }

    fn write(&self, language: Language, hostile: &[u8]) -> PathBuf {
        std::fs::write(self.hostile(language), hostile).expect("hostile file");
        if language == Language::Java {
            std::fs::write(
                self.root.join("src/Ok.java"),
                "class Ok { int f(int a) { return a + 1; } }\n",
            )
            .expect("ordinary file");
            return self.root.join("src");
        }
        std::fs::write(
            self.root.join("ok.ts"),
            "import { b } from './b';\nexport function f(a: number) { return a + b; }\n",
        )
        .expect("ordinary file");
        let list = self.root.join("list.tsv");
        let lines = ["d.ts", "ok.ts"].map(|name| format!("{}\t{name}", self.root.join(name).display()));
        std::fs::write(&list, lines.join("\n")).expect("list");
        list
    }

    /// Runs `subcommand` over the hostile file and the ordinary one, with `environment` added.
    pub fn run(&self, subcommand: &Subcommand, hostile: &[u8], settings: &[&str]) -> Ran {
        let input = self.write(subcommand.language, hostile);
        let out = self.root.join("out");
        let _ = std::fs::remove_file(&out);
        let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
        command.args(settings);
        match subcommand.name {
            "java" => command.arg(&input).args(["--rules", JAVA_PASSES, "--out"]).arg(&out),
            "java-structure" => command
                .args(["java-structure", "--structure"])
                .arg(&out)
                .arg("--classes")
                .arg(self.root.join("classes"))
                .arg("--project")
                .arg(&self.root)
                .arg("src"),
            "java-design-facts" => {
                let list = self.root.join("files.txt");
                std::fs::write(&list, "src/A.java\nsrc/Ok.java\n").expect("list");
                command
                    .args(["java-design-facts", "--out"])
                    .arg(&out)
                    .arg("--project")
                    .arg(&self.root)
                    .arg("--files")
                    .arg(&list)
            }
            "cpd" => command.args(["cpd", "--report"]).arg(&out).arg(&input),
            name => command.args([name, "--files"]).arg(&input).arg("--out").arg(&out),
        };
        let started = Instant::now();
        let finished = command.output().expect("engine runs");
        let took = started.elapsed();
        Ran {
            took,
            status: finished.status.code(),
            stderr: String::from_utf8_lossy(&finished.stderr).into_owned(),
            output: std::fs::read_to_string(&out).unwrap_or_default(),
        }
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Why the run did not survive: a crash, an exit status other than success (or the documented hand-back), or output
/// that is not what the subcommand writes.
pub fn problem(subcommand: &Subcommand, ran: &Ran) -> Option<String> {
    let tail: String = ran
        .stderr
        .chars()
        .rev()
        .take(400)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    match ran.status {
        Some(0) => {}
        Some(LEAVE_TO_JVM) if subcommand.may_leave => return None,
        status => return Some(format!("exit status {status:?}: {tail}")),
    }
    let valid = match subcommand.output {
        Output::Json => serde_json::from_str::<serde_json::Value>(&ran.output).is_ok(),
        Output::JsonLines => {
            ran.output
                .lines()
                .all(|line| serde_json::from_str::<serde_json::Value>(line).is_ok())
                && !ran.output.is_empty()
        }
        Output::Xml => ran.output.starts_with("<?xml"),
    };
    (!valid).then(|| {
        format!(
            "output is not valid {:?}: {}",
            subcommand.output,
            ran.output.chars().take(200).collect::<String>()
        )
    })
}

/// Whether the ordinary file kept its results: it is named in the output and not handed back.
pub fn kept_ordinary(subcommand: &Subcommand, ran: &Ran) -> bool {
    match subcommand.name {
        "typescript-structure" => ran.output.contains("\"source\":\"ok.ts\"") && !handed_back_file(ran, "ok.ts"),
        "typescript-lint" => !handed_back_file(ran, "ok.ts"),
        "typescript-reuse" | "typescript-import-extract" | "typescript-imports" => {
            lines(ran).any(|line| line["handBack"].is_null() && (line["file"] == "ok.ts" || line["path"] == "ok.ts"))
                && !handed_back_line(ran, "ok.ts")
        }
        "java" => ran.output.contains("Ok.java") && !unparsed_java(ran, "Ok.java"),
        _ => true,
    }
}

/// Whether the hostile file was handed back to the caller, in the form the subcommand uses for that. `cpd` reads
/// tokens, not trees, so nesting does not stop it; `typescript-imports`, a helper for tests, hands a file back only
/// on a panic and only has to list the file.
pub fn handed_back(subcommand: &Subcommand, ran: &Ran) -> bool {
    match subcommand.name {
        "typescript-lint" | "typescript-structure" => handed_back_file(ran, "d.ts"),
        "typescript-reuse" | "typescript-import-extract" => handed_back_line(ran, "d.ts"),
        "typescript-imports" => ran.output.lines().any(|line| line.contains("\"d.ts\"")),
        "java" => unparsed_java(ran, "A.java"),
        "java-structure" | "java-design-facts" => ran.status == Some(LEAVE_TO_JVM),
        _ => true,
    }
}

/// The JSON lines after the header line.
fn lines(ran: &Ran) -> impl Iterator<Item = serde_json::Value> + '_ {
    ran.output
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).unwrap_or_default())
}

/// Whether a JSON line hands the file back as one the engine could not read.
fn handed_back_line(ran: &Ran, name: &str) -> bool {
    lines(ran).any(|line| {
        line["handBack"]["reason"] == "unparsed"
            && line["handBack"]["file"]
                .as_str()
                .is_some_and(|file| file.ends_with(name))
    })
}

fn unparsed_java(ran: &Ran, name: &str) -> bool {
    handed_back_file(ran, name)
}

/// Whether the report hands the file back as one the engine could not read.
fn handed_back_file(ran: &Ran, name: &str) -> bool {
    let report: serde_json::Value = serde_json::from_str(&ran.output).unwrap_or_default();
    report["handBacks"].as_array().is_some_and(|hand_backs| {
        hand_backs.iter().any(|hand_back| {
            hand_back["reason"] == "unparsed" && hand_back["file"].as_str().is_some_and(|file| file.ends_with(name))
        })
    })
}
