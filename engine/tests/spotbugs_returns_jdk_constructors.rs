//! A dropped `new` of a JDK class whose constructor has no side effect is reported by
//! RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT, and so is a dropped `new` of a run class (named or anonymous) that only
//! extends such a class: SpotBugs reports the three drops of the `NullCipher` family below.
use std::process::Command;

#[test]
fn dropped_null_cipher_and_its_subclasses_are_reported() {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-returns-jdk-constructors-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let java = "import javax.crypto.NullCipher;\n\npublic class C {\n  void a() { new NullCipher(); }\n  static class N extends NullCipher {}\n  void b() { new N(); new NullCipher() {}; }\n}\n";
    std::fs::write(dir.join("C.java"), java).expect("write java");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut messages: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT"))
        .filter_map(|finding| finding["message"].as_str())
        .collect();
    messages.sort_unstable();
    assert_eq!(
        messages,
        [
            "Return value of new C$1(C) ignored, but method has no side effect",
            "Return value of new C$N() ignored, but method has no side effect",
            "Return value of new javax.crypto.NullCipher() ignored, but method has no side effect",
        ]
    );
}
