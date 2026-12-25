//! A class that extends itself, directly or through another one, is code `javac` rejects and a half-edited file
//! can hold. The SpotBugs checks must still end.
use std::process::Command;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

fn ends(case: &str, files: &[(&str, &str)]) {
    let root = std::env::temp_dir().join(format!("nitpicker-class-cycle-{case}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("p")).expect("dir");
    for (name, source) in files {
        std::fs::write(root.join("p").join(name), source).expect("source");
    }
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(root.join("out.json"))
        .spawn()
        .expect("engine runs");
    let start = Instant::now();
    let status = loop {
        if let Some(status) = engine.try_wait().expect("status") {
            break status;
        }
        if start.elapsed() > LIMIT {
            engine.kill().expect("kill");
            panic!("{case} did not end");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = std::fs::remove_dir_all(&root);
    assert!(status.success(), "{case}");
}

#[test]
fn classes_that_extend_each_other_end() {
    let a = "package p;\nclass A extends B { boolean e; }\n";
    let b = "package p;\nclass B extends A { boolean f; }\n";
    ends("two", &[("A.java", a), ("B.java", b)]);
    ends("itself", &[("A.java", "package p;\nclass A extends A {}\n")]);
}
