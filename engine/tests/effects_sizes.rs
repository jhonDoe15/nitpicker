use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const GROWS: &[&str] = &[
    "Grows.everything",
    "Grows.byOwner",
    "Grows.byIds",
    "Grows.looped",
    "Grows.indexed",
    "Grows.eachAdded",
    "Grows.appendedWhole",
    "Grows.mapped",
    "Grows.fromHelper",
    "Grows.throughParameter",
    "Grows.body",
    "Grows.bodyGetter",
    "Grows.queried",
    "Grows.plainSql",
    "Grows.namedSql",
    "Grows.read",
    "LookAlikes.viaArray",
    "Traps.byFirstName",
    "Mapped.annotated",
    "Mapped.xml",
    "Mapped.example",
    "Mapped.everyId",
    "Built.built",
    "Built.set",
    "Built.described",
    "Traps.seeded",
    "Traps.readAndKept",
    "Traps.topLevel",
    "Traps.cappedLater",
];
const STAYS: &[&str] = &[
    "Stays.literal",
    "Stays.array",
    "Stays.statuses",
    "Stays.constant",
    "Stays.top",
    "Stays.limited",
    "Stays.cut",
    "Stays.capped",
    "Stays.cappedApart",
    "Stays.copied",
    "Traps.widened",
    "Traps.latest",
];
const UNSURE: &[&str] = &[
    "Built.builtFixed",
    "Built.throughBase",
    "Built.resetByBase",
    "Built.appended",
    "Built.filledDefault",
    "Built.throughView",
    "Built.builtTrimmed",
    "Built.describedThenDrained",
    "Built.setTwice",
    "Built.setThenCleared",
    "Built.setThenDrained",
    "LookAlikes.page",
    "LookAlikes.byKind",
    "LookAlikes.grouped",
    "LookAlikes.distinct",
    "LookAlikes.firstTen",
    "LookAlikes.counted",
    "LookAlikes.batched",
    "LookAlikes.flushed",
    "LookAlikes.either",
    "LookAlikes.reassigned",
    "Stays.limitedSql",
    "Traps.guarded",
    "Traps.guardedEach",
    "Traps.twoBounds",
    "Traps.lastThree",
    "Traps.subCleared",
    "Traps.popped",
    "Traps.iteratorRemoved",
    "Traps.early",
    "Traps.capSometimes",
    "Traps.byIdsFixed",
    "Traps.setCopy",
    "Mapped.limitInText",
    "Mapped.substituted",
    "Mapped.limitInFragment",
    "Mapped.askedIds",
    "Mapped.rowBounds",
    "Mapped.distinctAsked",
    "Mapped.narrowedByHelper",
    "Mapped.criteriaHanded",
    "Mapped.exampleFromCaller",
    "Mapped.paged",
    "Mapped.pagedAbove",
    "Mapped.byId",
    "Mapped.someId",
    "Mapped.windowed",
    "Mapped.pageBounds",
    "Mapped.wrapped",
    "Mapped.calledFromElsewhere",
    "Traps.continued",
    "Traps.returnedEach",
    "Traps.trimmedResult",
    "Traps.retained",
    "Traps.trimmedByHelper",
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sizes")
}

fn sources(folder: &Path) -> Vec<PathBuf> {
    let walked = walkdir::WalkDir::new(folder).into_iter().filter_map(Result::ok);
    let files = walked.map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

fn run(command: &mut Command) -> String {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
    String::from_utf8(done.stdout).expect("text")
}

fn compile(source: &str, out: &Path, classpath: &[&Path]) {
    let mut javac = Command::new("javac");
    javac.args(["-g", "-proc:none", "-d"]).arg(out);
    if !classpath.is_empty() {
        javac
            .arg("-cp")
            .arg(std::env::join_paths(classpath).expect("class path"));
    }
    run(javac.args(sources(&fixtures().join(source))));
}

fn work() -> [PathBuf; 4] {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-sizes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("work folder");
    let [stubs, cases, oracle] = ["stubs", "cases", "oracle"].map(|name| root.join(name));
    compile("stubs", &stubs, &[]);
    compile("cases", &cases, &[&stubs]);
    compile("run", &oracle, &[&stubs, &cases]);
    [root, stubs, cases, oracle]
}

struct Answered {
    returns: BTreeMap<String, String>,
    sites: Vec<String>,
    reported: usize,
}

fn answers(root: &Path, stubs: &Path, cases: &Path) -> Answered {
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let resources = fixtures().join("resources");
    let lines = format!(
        "main {}\nclasspath {}\nresources {}\n",
        cases.display(),
        stubs.display(),
        resources.display()
    );
    std::fs::write(&input, lines).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    engine
        .args(["effects", "--debug", "effects-sizes", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output);
    run(&mut engine);
    let found = std::fs::read_to_string(root.join("effects.json.sizes.tsv")).expect("sizes");
    let rows: Vec<Vec<&str>> = found.lines().map(|line| line.split('\t').collect()).collect();
    let named = |row: &[&str]| {
        format!(
            "{}.{}",
            row[0]
                .trim_start_matches("cases.")
                .trim_start_matches("mybatis.")
                .trim_start_matches("fields."),
            row[1]
        )
    };
    let returned = rows.iter().filter(|row| row[3] == "return");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let violations = report["violations"].as_array().expect("violations");
    Answered {
        returns: returned.map(|row| (named(row), row[4].to_string())).collect(),
        sites: rows
            .iter()
            .map(|row| format!("{} {} {}", named(row), row[3], row[4]))
            .collect(),
        reported: violations
            .iter()
            .filter(|found| found["rule"] == "DataSizedCollection")
            .count(),
    }
}

#[test]
fn every_answer_holds_when_the_cases_run_with_little_and_much_data() {
    let [root, stubs, cases, oracle] = work();
    let answered = answers(&root, &stubs, &cases);
    let classpath = std::env::join_paths([&stubs, &cases, &oracle]).expect("class path");
    let observed = run(Command::new("java").arg("-cp").arg(classpath).arg("Oracle"));
    let grew: BTreeMap<&str, bool> = observed
        .lines()
        .map(|line| {
            let parts: Vec<&str> = line.split(' ').collect();
            (
                parts[0],
                parts[2].parse::<u32>().expect("size") > parts[1].parse::<u32>().expect("size"),
            )
        })
        .collect();
    let mut wrong = Vec::new();
    let expected = [(GROWS, "data"), (STAYS, "fixed"), (UNSURE, "unknown")];
    for (names, verdict) in expected {
        for name in names {
            let answer = answered.returns.get(*name).map_or("missing", String::as_str);
            if answer != verdict {
                wrong.push(format!("{name}: expected {verdict}, answered {answer}"));
            }
            let held = match answer {
                "data" => grew[name],
                "fixed" => !grew[name],
                _ => true,
            };
            if !held {
                wrong.push(format!("{name}: answered {answer}, but running it says otherwise"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(
        grew.len(),
        GROWS.len() + STAYS.len() + UNSURE.len(),
        "every case has an expected answer"
    );
    let looked = [
        "Grows.looped loop data",
        "Grows.eachAdded each data",
        "Grows.stored save data",
        "Stays.stored save fixed",
    ];
    for site in looked {
        assert!(
            answered.sites.iter().any(|found| found == site),
            "{site} missing from {:#?}",
            answered.sites
        );
    }
    let data = answered.sites.iter().filter(|found| found.ends_with(" data")).count();
    assert!(
        answered.reported > 0 && answered.reported <= data,
        "{} rows reported",
        answered.reported
    );
}
