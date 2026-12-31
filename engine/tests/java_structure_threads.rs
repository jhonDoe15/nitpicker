use std::process::Command;

fn described(folder: &std::path::Path, threads: &str) -> (Option<i32>, String, Vec<u8>, Vec<u8>) {
    let (structure, classes) = (folder.join("structure.json"), folder.join("classes.json"));
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .env("RAYON_NUM_THREADS", threads)
        .args(["java-structure", "--project"])
        .arg(folder)
        .arg("--structure")
        .arg(&structure)
        .arg("--classes")
        .arg(&classes)
        .arg("src")
        .output()
        .expect("engine");
    let read = |path| std::fs::read(path).unwrap_or_default();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), errors, read(structure), read(classes))
}

fn project(name: &str, broken: bool) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-structure-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).expect("folder");
    for at in 0..40 {
        let end = if broken && at % 3 == 0 { "" } else { "}" };
        let source = format!("class C{at} {{ void m(int a) {{ if (a > {at}) {{ m(a - 1); }} }} {end}");
        std::fs::write(folder.join(format!("src/C{at:02}.java")), source).expect("source");
    }
    folder
}

#[test]
fn what_it_writes_and_reports_does_not_depend_on_the_threads() {
    for (name, broken, status) in [("whole", false, 0), ("broken", true, 3)] {
        let folder = project(name, broken);
        let alone = described(&folder, "1");
        assert_eq!(alone.0, Some(status), "{}", alone.1);
        assert_eq!(described(&folder, "8"), alone);
        std::fs::remove_dir_all(&folder).expect("cleanup");
    }
}
