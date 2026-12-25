//! `typeIs` sees the supertypes of a class of the sources built or written raw, or with a diamond.
use std::process::Command;

#[test]
fn a_raw_or_diamond_construction_keeps_its_supertypes() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-raw-supers-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src/a")).expect("folder");
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).expect("file");
    write("src/a/Base.java", "package a; public class Base {}\n");
    write("src/a/GBase.java", "package a; public class GBase<S> {}\n");
    write(
        "src/a/GSub.java",
        "package a; public class GSub<T extends GSub<T>> extends Base {}\n",
    );
    write("src/a/Raw.java", "package a; public class Raw extends GBase {}\n");
    write(
        "src/U.java",
        "import a.*;\nclass U {\n Object a = new GSub<>();\n Object b = new GSub();\n Object c = new GSub<String>();\n Object d = new Raw();\n}\n",
    );
    write(
        "rule.yaml",
        "id: sub\nlanguage: java\nmessage: subtype\nmatch:\n  xpath: //ConstructorCall[ClassType[pmd-java:typeIs('a.Base') or pmd-java:typeIs('a.GBase')]]\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .current_dir(&folder)
        .args(["java", "src", "--custom-rules", "rule.yaml", "--rules", "custom/sub"])
        .output()
        .expect("engine");
    let _ = std::fs::remove_dir_all(&folder);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter_map(|found| found["line"].as_u64())
        .collect();
    assert_eq!(lines, [3, 4, 5, 6]);
}
