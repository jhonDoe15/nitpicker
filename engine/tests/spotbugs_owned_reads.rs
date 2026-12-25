//! AT_STALE_THREAD_WRITE_OF_PRIMITIVE reads that stay on the writing thread (#4058), each next to a twin that is
//! still reported. These depart from SpotBugs on purpose (see "Known differences from SpotBugs" in the engine README).
use std::process::Command;

fn lines(files: &[(&str, &str)], flags: &[&str]) -> Vec<(String, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-owned-reads-{run}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, source) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|name| name.starts_with("AT_")))
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .unwrap_or_default()
                .rsplit('/')
                .next()
                .unwrap_or_default();
            (file.to_string(), finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort();
    found
}

/// A class whose static `go()` runs a copy of its own and reads the flag back.
fn runner(name: &str, extra: &str, between: &str) -> (String, String) {
    let source = format!(
        "package e;

class {name} implements Runnable {{
  boolean done;
  static Object seen;

  public void run() {{
    done = true;
  }}
{extra}
  static boolean go() {{
    {name} copy = new {name}();
    copy.run();
    {between}
    return copy.done;
  }}
}}
"
    );
    (format!("e/{name}.java"), source)
}

fn edited(file: (String, String), from: &str, to: &str) -> (String, String) {
    (file.0, file.1.replace(from, to))
}

fn reported(files: &[(String, String)], flags: &[&str]) -> Vec<String> {
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect();
    lines(&borrowed, flags)
        .into_iter()
        .map(|(file, _)| file.trim_end_matches(".java").to_string())
        .collect()
}

#[test]
fn a_flag_read_back_from_the_readers_own_object_is_not_reported() {
    let files = [runner("Solo", "", "")];
    assert_eq!(reported(&files, &[]), Vec::<String>::new());
    assert_eq!(reported(&files, &["--spotbugs-exact"]), ["Solo"]);
}

#[test]
fn an_object_that_can_reach_another_thread_is_still_reported() {
    let files = [
        runner("Handed", "", "new Thread(copy).start();"),
        runner("Kept", "", "seen = copy;"),
        runner(
            "Returned",
            "  static Object make() {\n    Returned made = new Returned();\n    return made.done ? made : null;\n  }\n",
            "",
        ),
        runner("Shared", "  boolean peek() {\n    return done;\n  }\n", ""),
        runner("Leaking", "  void publish() {\n    seen = this;\n  }\n", ""),
        runner("Deferred", "  Runnable later() {\n    return () -> run();\n  }\n", ""),
        runner("Inherited", "  void spin() {\n    notifyAll();\n  }\n", ""),
    ];
    assert_eq!(
        reported(&files, &[]),
        [
            "Deferred",
            "Handed",
            "Inherited",
            "Kept",
            "Leaking",
            "Returned",
            "Shared"
        ]
    );
}

const JOB: &str = "package play.jobs;

public class Job implements Runnable {
  public void run() {}

  public void doJob() {}
}
";

const SYNC: &str = "package e;

public class SyncJob extends play.jobs.Job {
  private boolean done;

  public void doJob() {
    finish();
    imbibe(done);
  }

  private void finish() {
    done = true;
  }

  private void imbibe(boolean value) {}
}
";

#[test]
fn a_flag_one_play_job_writes_and_reads_is_not_reported() {
    let files = [("play/jobs/Job.java", JOB), ("e/SyncJob.java", SYNC)];
    assert_eq!(lines(&files, &[]), []);
    assert_eq!(lines(&files, &["--spotbugs-exact"]), [("SyncJob.java".to_string(), 12)]);
}

#[test]
fn a_flag_a_play_job_with_a_result_reads_is_not_reported() {
    let result = SYNC.replace("public void doJob()", "public void doJobWithResult()");
    let job = JOB.replace("public void doJob()", "public void doJobWithResult()");
    assert_eq!(
        lines(&[("play/jobs/Job.java", &job), ("e/SyncJob.java", &result)], &[]),
        []
    );
}

/// A static field, a field the local's name shadows elsewhere in the method, and an inner class that writes through
/// the copy are all still reported; a static call and `this(...)` do not let the object out.
#[test]
fn reads_that_are_not_of_the_owned_object_are_still_reported() {
    let shadowed = "package e;

class Shadow implements Runnable {
  static Shadow other;
  boolean done;

  public void run() {
    done = true;
  }

  static boolean go() {
    boolean seen = other.done;
    {
      Shadow other = new Shadow();
      other.run();
    }
    return seen;
  }
}
";
    let files = [
        ("e/Shadow.java".to_string(), shadowed.to_string()),
        edited(runner("Fixed", "", ""), "boolean done;", "static boolean done;"),
        runner(
            "Member",
            "  class Poke {\n    void poke() {\n      run();\n    }\n  }\n",
            "",
        ),
    ];
    assert_eq!(reported(&files, &[]), ["Fixed", "Member", "Shadow"]);
    let chained = runner(
        "Chained",
        "  Chained() {\n    this(1);\n  }\n\n  Chained(int n) {\n    String.valueOf(n);\n  }\n",
        "",
    );
    let helped = runner(
        "Helped",
        "  static void note() {}\n\n  void tidy() {\n    note();\n  }\n",
        "",
    );
    assert_eq!(reported(&[chained, helped], &[]), Vec::<String>::new());
}

#[test]
fn a_play_job_flag_another_method_reads_is_still_reported() {
    let polled = SYNC.replace(
        "  private void imbibe",
        "  public boolean isDone() {\n    return done;\n  }\n\n  private void imbibe",
    );
    assert_eq!(
        lines(&[("play/jobs/Job.java", JOB), ("e/SyncJob.java", &polled)], &[]),
        [("SyncJob.java".to_string(), 12)]
    );
}
