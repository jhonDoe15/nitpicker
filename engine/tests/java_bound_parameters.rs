//! A method whose every parameter carries a framework binding annotation gets `boundParameters`;
//! a same-named annotation the file does not import from a framework package does not count.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const HANDLERS: &str = r#"package demo;

import org.springframework.graphql.data.method.annotation.*;
import org.springframework.web.bind.annotation.RequestParam;

public class Handlers {
  @QueryMapping
  public Mono<Result> orders(@Argument("vendorRef") Long vendorRef, @Argument("since") LocalDate since,
                             @Argument("shade") Shade shade, @Argument("maxRows") Integer maxRows) {
    return null;
  }

  @GetMapping("/rows/{id}")
  public Result qualified(@org.springframework.web.bind.annotation.PathVariable("id") long id,
                          @RequestParam("q") String query) {
    return null;
  }

  @QueryMapping
  public Result mixed(@Argument("vendorRef") Long vendorRef, OrderService orders) {
    return null;
  }

  @QueryMapping
  public Result unannotated(@Argument("vendorRef") Long vendorRef, Long extra) {
    return null;
  }

  public void plain(int a, int b, int c, int d) {}

  public void none() {}
}
"#;

const LOOKALIKES: &str = r#"package demo;

import com.example.Argument;

public class Lookalikes {
  @interface QueryParam {}
  @interface ContextValue {}

  public void own(@Argument String a, @QueryParam String b) {}

  public void foreign(@com.example.Argument String a) {}

  public void bare(@ContextValue String a) {}
}
"#;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

fn structure_of(project: &Path) -> Value {
    let out = scratch("bound-parameters-out");
    let (structure, classes) = (out.join("structure.json"), out.join("classes.json"));
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-structure", "--structure"])
        .arg(&structure)
        .arg("--classes")
        .arg(&classes)
        .arg("--project")
        .arg(project)
        .arg("src/main/java")
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&structure).expect("file")).expect("json");
    let _ = std::fs::remove_dir_all(out);
    report
}

fn flagged(report: &Value, name: &str) -> Option<Value> {
    report["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|entry| entry["name"] == name)
        .unwrap_or_else(|| panic!("no entry named {name}"))
        .get("boundParameters")
        .cloned()
}

#[test]
fn only_framework_bindings_flag_a_method() {
    let project = scratch("bound-parameters");
    let sources = project.join("src/main/java/demo");
    std::fs::create_dir_all(&sources).expect("folder");
    std::fs::write(sources.join("Handlers.java"), HANDLERS).expect("source");
    std::fs::write(sources.join("Lookalikes.java"), LOOKALIKES).expect("source");

    let report = structure_of(&project);
    assert_eq!(flagged(&report, "Handlers.orders"), Some(Value::Bool(true)));
    assert_eq!(flagged(&report, "Handlers.qualified"), Some(Value::Bool(true)));
    assert_eq!(flagged(&report, "Handlers.mixed"), None);
    assert_eq!(flagged(&report, "Handlers.unannotated"), None);
    assert_eq!(flagged(&report, "Handlers.plain"), None);
    assert_eq!(flagged(&report, "Handlers.none"), None);
    assert_eq!(flagged(&report, "Lookalikes.own"), None);
    assert_eq!(flagged(&report, "Lookalikes.foreign"), None);
    assert_eq!(flagged(&report, "Lookalikes.bare"), None);

    let _ = std::fs::remove_dir_all(project);
}
