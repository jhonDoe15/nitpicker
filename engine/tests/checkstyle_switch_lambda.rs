//! LambdaParameterName on arrow-switch branches whose body is a lambda (#4151): the case constant is not a lambda
//! parameter, and the lambda the branch holds is still checked.
use std::process::Command;

const SOURCE: &str = "package e;

class T {
  Object f(Color color) {
    return switch (color) {
      case RED -> s -> s.isHot();
      case BLUE, GREEN -> s -> s.level() > 0;
      case CYAN -> Bad -> false;
      case PINK, TEAL -> (Worse) -> false;
      case GREY -> first -> Second -> false;
      default -> Third -> false;
    };
  }
}
";

fn names(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-switch-lambda-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/T.java"), source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.contains("LambdaParameterName"))
        })
        .map(|finding| {
            let name = finding["message"]
                .as_str()
                .and_then(|message| message.split('\'').nth(1));
            (finding["line"].as_u64().expect("line"), name.expect("name").to_string())
        })
        .collect();
    found.sort();
    found
}

#[test]
fn case_constants_are_not_lambda_parameters() {
    let expected = [(8, "Bad"), (9, "Worse"), (10, "Second"), (11, "Third")];
    assert_eq!(names(SOURCE), expected.map(|(line, name)| (line, name.to_string())));
}
