//! Code mid-edit can declare a class that extends itself or a pair that extend each other: the hashCode patterns
//! stop on the loop and report nothing for it, so the run ends.
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn hashcode_patterns_end_on_a_superclass_loop() {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-hashcode-cycles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("c")).expect("temp dir");
    let equals = "int f; public boolean equals(Object o) { return o != null; }";
    let java = format!(
        "package c;\nclass Self extends Self {{ {equals} }}\nclass Left extends Right {{ {equals} }}\nclass Right extends Left {{ }}\npublic class Below extends Left {{ int g; }}\n"
    );
    std::fs::write(dir.join("c").join("Below.java"), java).expect("write java");
    let out = dir.join("out.json");
    let patterns = "HE_EQUALS_USE_HASHCODE,HE_EQUALS_NO_HASHCODE,HE_INHERITS_EQUALS_USE_HASHCODE";
    let mut child = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args([
            "--rules",
            "_SpotBugs",
            "--spotbugs-exact",
            "--spotbugs-only",
            patterns,
            "--out",
        ])
        .arg(&out)
        .spawn()
        .expect("engine runs");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if started.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("the engine did not end on a superclass loop");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(report["findings"].as_array().map(Vec::len), Some(0), "{report}");
}
