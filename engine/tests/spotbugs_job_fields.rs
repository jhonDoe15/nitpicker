use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn lines(job: &str, others: &[(&str, &str)]) -> Vec<u64> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-job-fields-{run}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, text) in std::iter::once(&("m/MetricJob.java", job)).chain(others) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let findings = report["findings"].as_array().expect("findings").iter();
    let atomicity = findings.filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("AT_")));
    atomicity
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect()
}

const JOB: &str = "package m;
class MetricJob implements Runnable {
  long from;
  MetricJob(long f) { from = f; }
  public void run() {
    from = from - from % 10;
    compute();
  }
  private void compute() { System.out.println(from); }
}
";

#[test]
fn a_package_private_field_only_the_job_touches_is_not_shared() {
    assert_eq!(lines(JOB, &[]), Vec::<u64>::new());
    let own = "package m;\nclass Range { long from; long size(Range other) { return other.from - from; } }\n";
    assert_eq!(lines(JOB, &[("m/Range.java", own)]), Vec::<u64>::new());
    let elsewhere = "package n;\nclass Range { Object from; Object of(Range other) { return other.from; } }\n";
    assert_eq!(lines(JOB, &[("n/Range.java", elsewhere)]), Vec::<u64>::new());
}

#[test]
fn a_field_other_code_can_touch_is_still_reported() {
    for open in ["public long from;", "protected long from;", "static long from;"] {
        assert_eq!(lines(&JOB.replace("long from;", open), &[]), [6], "{open}");
    }
    let others = [
        "class Watch { long of(MetricJob job) { return job.from; } }",
        "class Watch { MetricJob job; void reset() { this.job.from = 0; } }",
        "class Watch { static MetricJob job() { return null; } long of() { return job().from; } }",
        "class Watch { long of(Missing job) { return job.next().from; } }",
        "class Watch extends MetricJob { Watch() { super(1); } long of() { return from; } }",
    ];
    for other in others {
        assert_eq!(
            lines(JOB, &[("m/Watch.java", &format!("package m;\n{other}\n"))]),
            [6],
            "{other}"
        );
    }
    for other in &others[..3] {
        assert_eq!(lines(&format!("{JOB}{other}\n"), &[]), [6], "beside: {other}");
    }
    let bare = |text: &str| text.replace("package m;", "");
    assert_eq!(lines(&bare(JOB), &[("m/Watch.java", others[0])]), [6]);
    assert_eq!(
        lines(&JOB.replace("private void compute", "public void compute"), &[]),
        [6]
    );
}
