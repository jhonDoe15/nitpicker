//! `skipped-construction-check`: the reported writer next to the legitimate code that looks like it.
use serde_json::Value;
use std::process::Command;

const NODE: &str = "package p;
public class Node {
    private int executors;
    private int retries;
    private int limit;
    private String source;
    private String label;
    private int unused;
    private int checked;
    private int revalidated;

    public Node(int executors, int retries, int limit, String text, String label, int unused, int checked,
            int revalidated) {
        if (executors <= 0 || retries <= 0 || unused <= 0 || checked <= 0 || revalidated <= 0) {
            throw new IllegalArgumentException();
        }
        if (limit <= 0) throw new IllegalArgumentException();
        this.executors = executors;
        this.retries = retries;
        this.limit = limit;
        this.unused = unused;
        this.checked = checked;
        this.revalidated = revalidated;
        if (text.endsWith(\".json\")) {
            this.source = text;
        }
        if (label == null) throw new IllegalArgumentException();
        this.label = label;
    }

    public void setExecutors(int n) { this.executors = n; }
    public void setRetries(int n) { this.retries = positive(n); }
    public void setLimit(int n) { this.limit = 10; }
    public void setSource(String text) { this.source = text; }
    public void setLabel(String label) { this.label = label; }
    public void setUnused(int n) { this.unused = n; }
    public void setChecked(int n) { if (n > 0) this.checked = n; }
    public void setRevalidated(int n) { this.revalidated = n; }
    public void start() { if (revalidated <= 0) throw new IllegalStateException(); source = \"a\"; }

    private static int positive(int n) { return Math.max(n, 1); }
}";

const CALLER: &str = "package p;
class Caller {
    void use(Node node, int n) {
        node.setExecutors(n);
        node.setRetries(n);
        node.setLimit(n);
        node.setSource(\"x\");
        node.setLabel(\"y\");
        node.setChecked(n);
        node.setRevalidated(n);
    }
}";

#[test]
fn reports_only_the_used_writer_that_skips_the_check() {
    let work = std::env::temp_dir().join(format!("nitpicker-engine-skipped-{}", std::process::id()));
    std::fs::create_dir_all(&work).expect("temporary folder");
    std::fs::write(work.join("Node.java"), NODE).expect("source");
    std::fs::write(work.join("Caller.java"), CALLER).expect("source");
    let list = work.join("files.txt");
    std::fs::write(&list, "Node.java\nCaller.java").expect("list");
    let out = work.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["state", "--language", "java", "--whole-project", "--skipped-checks", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(&list)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let found: Vec<&str> =
        report["findings"].as_array().expect("findings").iter().filter_map(|row| row["message"].as_str()).collect();
    assert_eq!(found, ["Node.setExecutors stores executors without the check a constructor makes: executors > 0"]);
}
