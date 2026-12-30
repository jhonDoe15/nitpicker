use super::{Kept, Opened, Step, opened, read, run};
use crate::typescript::SharedFile;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;

/// A folder of the test's own, removed at its end.
struct Folder(PathBuf);

impl Folder {
    fn of(name: &str, files: &[(&str, &str)]) -> Folder {
        let folder = Folder(std::env::temp_dir().join(format!("nitpicker-pass-{name}-{}", std::process::id())));
        std::fs::create_dir_all(&folder.0).expect("the test's folder");
        for (file, text) in files {
            std::fs::write(folder.at(file), text).expect("a file");
        }
        folder
    }

    fn at(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the test's folder");
    }
}

fn place(parsed: &SharedFile) -> usize {
    std::ptr::from_ref(parsed) as usize
}

#[test]
fn a_file_is_parsed_once_for_every_reader_of_the_same_text() {
    let folder = Folder::of("shared", &[("a.ts", "export const a = 1;\n")]);
    opened(&folder.at("a.ts"), |file| {
        let text = file.text().expect("a text");
        let first = file.script(text, place);
        assert_eq!(file.script(text, place), first);
        assert_eq!(file.side().map(place), Some(first));
    });
}

#[test]
fn a_reader_of_another_text_gets_its_own_parse() {
    let folder = Folder::of("returns", &[("a.ts", "\u{feff}let a;\r\nlet b;\r\n")]);
    opened(&folder.at("a.ts"), |file| {
        assert_eq!(file.text(), Some("let a;\nlet b;\n"));
        let shown = |parsed: &SharedFile| (place(parsed), parsed.text.to_string());
        let (shared, _) = file.script("let a;\nlet b;\n", shown);
        let (own, text) = file.script("let a;\r\nlet b;\r\n", shown);
        assert_eq!(text, "let a;\r\nlet b;\r\n");
        assert_ne!(own, shared);
    });
}

#[test]
fn a_file_read_on_the_side_is_as_the_compiler_takes_it() {
    let typed = "export const a: number = 1;\n";
    let folder = Folder::of("side", &[("a.js", typed), ("b.ts", "let = ;\n"), ("c.json", "{}")]);
    let statements = |file: &str| {
        opened(&folder.at(file), |file| {
            file.side().map(|parsed| parsed.program.body.len())
        })
    };
    assert_eq!(statements("a.js"), Some(1));
    assert_eq!(statements("b.ts"), None);
    assert_eq!(statements("c.json"), Some(0));
    assert_eq!(statements("missing.ts"), None);
}

/// Notes the text of each of its files, and where in memory it was.
struct Noting<'t> {
    files: Vec<PathBuf>,
    read: Kept<Option<(String, usize)>>,
    noted: &'t Mutex<Vec<Vec<Option<(String, usize)>>>>,
}

impl Step for Noting<'_> {
    fn files(&self) -> Vec<PathBuf> {
        self.files.clone()
    }

    fn read(&self, at: usize, file: &Opened) {
        let noted = file.text().map(|text| (text.to_string(), text.as_ptr() as usize));
        self.read.keep(at, noted);
    }

    fn finish(self: Box<Self>) {
        self.noted
            .lock()
            .expect("the notes")
            .push(self.read.into_files().collect());
    }
}

#[test]
fn each_step_reads_its_own_files_in_their_order_and_shares_those_of_others() {
    let folder = Folder::of("steps", &[("a.ts", "a"), ("b.ts", "b"), ("c.ts", "c")]);
    let noted = Mutex::new(Vec::new());
    let step = |files: &[&str]| {
        let files: Vec<PathBuf> = files.iter().map(|file| folder.at(file)).collect();
        Box::new(Noting {
            read: Kept::of(files.len()),
            files,
            noted: &noted,
        })
    };
    let steps = [step(&["c.ts", "missing.ts", "a.ts"]), step(&["b.ts", "c.ts", "c.ts"])];
    read(&[&*steps[0], &*steps[1]]);
    steps.into_iter().for_each(Step::finish);
    let noted = noted.into_inner().expect("the notes");
    let texts = |at: usize| -> Vec<Option<&str>> {
        noted[at]
            .iter()
            .map(|read| read.as_ref().map(|(text, _)| text.as_str()))
            .collect()
    };
    assert_eq!(texts(0), [Some("c"), None, Some("a")]);
    assert_eq!(texts(1), [Some("b"), Some("c"), Some("c")]);
    assert_eq!(noted[0][0], noted[1][1]);
}

#[test]
fn a_command_that_stops_leaves_the_others_their_answers() {
    let folder = Folder::of("command", &[("a.ts", "export const a = 1;\n"), ("files", "a.ts\n")]);
    let shown = |file: &str| folder.at(file).to_str().expect("a path").to_string();
    let command = |name: &str, out: &str, files: &str| {
        json!([
            name,
            "--project",
            shown(""),
            "--files",
            shown(files),
            "--out",
            shown(out)
        ])
        .to_string()
    };
    let steps = [
        command("unrounded-cents", "cents", "files"),
        command("stale-prop-copy", "copies", "missing"),
        command("lossy-json-type", "types", "files"),
    ];
    std::fs::write(folder.at("steps"), steps.join("\n")).expect("the steps");
    run(&["--steps".into(), shown("steps"), "--out".into(), shown("answers")]);
    let answers = std::fs::read_to_string(folder.at("answers")).expect("the answers");
    let ended: Vec<Value> = answers
        .lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    let stopped = |ended: &Value| ended.get("status").is_some();
    assert_eq!(ended.iter().map(stopped).collect::<Vec<_>>(), [false, true, false]);
    let written = |file: &str| folder.at(file).is_file();
    assert_eq!(
        [written("cents"), written("copies"), written("types")],
        [true, false, true]
    );
}
