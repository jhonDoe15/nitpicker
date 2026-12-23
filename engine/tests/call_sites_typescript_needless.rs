use serde_json::Value;
use std::process::Command;

const SOURCE: &str = "\
function folded(flag: boolean, items: string[]) { return flag ? items : []; }
function padded(items: string[], width?: number) { return [items, width]; }
function plain(encoding: string) { return encoding; }
function varied(flag: boolean) { return flag ? 1 : 2; }
function spread(flag?: boolean) { return flag; }
function once(flag?: boolean) { return flag; }
function passedOn(flag?: boolean) { return flag; }
const typed: (flag?: boolean) => void = (flag?: boolean) => flag;
export function main(rest: [boolean], items: string[]) {
  folded(true, items);
  folded(true, items);
  padded(items);
  padded(items);
  plain('utf8');
  plain('utf8');
  varied(true);
  varied(false);
  spread();
  spread(...rest);
  once();
  items.forEach(passedOn);
  passedOn();
  typed();
  typed();
}
";

#[test]
fn lists_the_parameters_no_caller_chooses() {
    let work = std::env::temp_dir().join(format!("nitpicker-engine-needless-{}", std::process::id()));
    std::fs::create_dir_all(work.join("src")).expect("folder");
    std::fs::write(work.join("src/a.ts"), SOURCE).expect("source");
    std::fs::write(work.join("files.txt"), "src/a.ts").expect("list");
    let out = work.join("calls.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["call-sites", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(work.join("files.txt"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let facts: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let listed = facts["needlessParameters"].as_array().expect("needless parameters");
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let found: Vec<(String, String)> = listed
        .iter()
        .map(|one| (text(&one["name"]), text(&one["value"])))
        .collect();
    assert_eq!(
        found,
        vec![
            ("folded".to_string(), "true".to_string()),
            ("padded".to_string(), String::new())
        ]
    );
}
