//! IncompatibleArgumentType reads `@CompatibleWith` from class files: on the called method, and on the method an
//! override in a class file stands for. The library is compiled with javac, the uses compile against its class files.
use std::path::Path;
use std::process::Command;

const ANNOTATION: &str = "tests/fixtures/errorprone/com/google/errorprone/annotations/CompatibleWith.java";

const LIBRARY: &str = "package lib;
import com.google.errorprone.annotations.CompatibleWith;

public class Store<K> {
  public void get(@CompatibleWith(\"K\") Object key) {}

  public static class Named extends Store<String> {
    @Override
    public void get(Object key) {}
  }
}
";

const USES: &str = "package use;
import lib.Store;

class Cases {
  void calls(Store<String> store, Store.Named named) {
    store.get(\"a\");
    store.get(1);
    named.get(2);
  }
}
";

#[test]
fn compatible_with_is_read_from_class_files_and_from_the_overridden_method() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-engine-compatible-with-classes-{}",
        std::process::id()
    ));
    let (library, classes, sources) = (dir.join("library"), dir.join("classes"), dir.join("sources"));
    for folder in [&library, &classes, &sources] {
        std::fs::create_dir_all(folder).expect("folder");
    }
    std::fs::write(library.join("Store.java"), LIBRARY).expect("library");
    std::fs::write(sources.join("Cases.java"), USES).expect("uses");
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let compiled = Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .arg(library.join("Store.java"))
        .arg(root.join(ANNOTATION))
        .env_remove("JAVA_TOOL_OPTIONS")
        .status()
        .expect("javac runs");
    assert!(compiled.success());
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&sources)
        .args(["--rules", "_ErrorProne", "--classpath"])
        .arg(&classes)
        .arg("--out")
        .arg(&out)
        .arg("--errorprone-only")
        .arg("IncompatibleArgumentType")
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    let message = |argument: &str, kind: &str, required: &str| {
        format!(
            "[IncompatibleArgumentType] Argument '{argument}' should not be passed to this method. Its type {kind} is not compatible with the required type: {required}."
        )
    };
    assert_eq!(
        rows,
        vec![(7, message("1", "int", "String")), (8, message("2", "int", "String"))],
        "the engine hands nothing back here: {report}"
    );
}
